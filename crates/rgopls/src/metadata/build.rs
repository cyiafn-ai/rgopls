//! The packages of a load as packages of the graph: gopls's
//! `Snapshot.load` from the return of `packages.Load` on, and its
//! `buildMetadata`.

use std::sync::Arc;

use gosyntax::literal::quote;

use super::names::{Id, ImportPath, PkgPath};
use super::package::{Import, Package, of_arguments};
use super::shared::Shared;
use crate::filters::Folder;
use crate::load::{self, ARGUMENTS, Loaded, Problem};
use crate::views::in_dir;

/// The error of a load for which the `go` command listed nothing
/// that gopls takes: its `errNoPackages` as `Snapshot.load` wraps it.
pub const NOTHING: &str = "packages.Load error: no packages returned";

/// What a load was for, as far as its packages go.
#[derive(Clone, Copy, Debug)]
pub struct Scope<'a> {
    /// The directory the `go` command ran in.
    pub dir: &'a str,
    /// Whether the load asked for one file that is a program of its
    /// own.
    pub standalone: bool,
    /// The queries that asked for a whole module, each with the path
    /// of the module.
    pub modules: &'a [(String, String)],
    /// The filter of the view.
    pub filter: &'a Folder,
}

/// The errors `go list` gave in place of the packages of one module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleError {
    /// The path of the module.
    pub path: String,
    /// What is wrong with it.
    pub errors: Vec<Problem>,
}

/// The errors `go list` gave in place of the packages of modules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleErrors {
    /// The errors of each module, in the order of the paths.
    pub by_module: Vec<ModuleError>,
}

impl ModuleErrors {
    /// The error of the load: gopls's `moduleErrorMap.Error`.
    #[must_use]
    pub fn text(&self) -> String {
        let lines = self.by_module.iter().map(|module| {
            let first = module.errors.first().map_or("", |error| error.msg.as_str());
            format!("\t{}:{first}\n", module.path)
        });
        let lines: Vec<String> = lines.collect();
        format!("{} modules have errors:\n{}", lines.len(), lines.concat())
    }

    /// The last thing the `go` command said of the module with the
    /// path `module`, as an error of the load.
    #[must_use]
    pub fn last_of(&self, module: &str) -> Option<String> {
        let found = self.by_module.iter().find(|known| known.path == module)?;
        found.errors.last().map(Problem::text)
    }
}

/// The packages a load found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The packages for the graph, in the order of their IDs.
    pub packages: Vec<Package>,
    /// What `go list` said of modules it could not load, which is the
    /// error of the load after its packages went into the graph.
    pub module_errors: Option<ModuleErrors>,
}

/// What gopls makes of a load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The file of the package `builtin`, if the load listed it
    /// before it failed.
    pub builtin: Option<String>,
    /// The packages that were asked for and that gopls logs with the
    /// setting `verboseOutput`, by their places in the load and in
    /// its order: all up to the one that ends the load, but those
    /// that stand for a module.
    pub told: Vec<usize>,
    /// The packages, or the error that ends the load before the graph
    /// changes.
    pub outcome: Result<Found, String>,
}

/// The walk from the packages of a load that were asked for to all
/// they import.
struct Walk<'a> {
    loaded: &'a Loaded,
    load_dir: Arc<str>,
    shared: Shared<'a>,
    /// The names of the packages of the load that keep theirs in the
    /// graph, by their places, as far as they were asked for.
    known: Vec<Option<Names>>,
    /// Whether the package at each place of the load was looked at.
    seen: Vec<bool>,
    /// The packages made so far, each at the place it has in the
    /// load.
    made: Vec<Option<Package>>,
    /// The IDs made with a file behind them. Two packages of a load
    /// can come to one, and then the first counts.
    renamed: Vec<Id>,
    /// The packages to make: places among those of the load, each
    /// with whether it is for a file that is a program of its own.
    due: Vec<(usize, bool)>,
}

/// What stands behind the ID and the path of a package of the load
/// in the graph, or nothing for a package the graph cannot take. The
/// package of files named on a command line gets the path of its one
/// Go file behind both, or else of the first file that build
/// constraints leave out, because a session can have several such
/// packages. With several Go files, or no file at all, gopls has no
/// name for it. Every other package keeps its names.
fn suffix(package: &load::Package) -> Option<&str> {
    if !of_arguments(&package.id) {
        return Some("");
    }
    match (package.go_files.as_slice(), package.ignored_files.first()) {
        ([file], _) | ([], Some(file)) => Some(file),
        _ => None,
    }
}

/// The ID and the path of a package in the graph.
type Names = (Id, PkgPath);

/// What a package imports, both ways gopls keeps it.
struct Edges {
    by_import: Vec<Import>,
    by_path: Vec<(PkgPath, Id)>,
}

impl Walk<'_> {
    /// The ID and the path in the graph of `package`, the one at `at`
    /// of the load, which keeps its names.
    fn names(&mut self, at: usize, package: &load::Package) -> Names {
        if let Some(Some(known)) = self.known.get(at) {
            return known.clone();
        }
        // An ID stands at one place of a load, so no other text of
        // the load is the same but the path of its own package.
        let id: Arc<str> = Arc::from(package.id.as_str());
        let path = if package.pkg_path == package.id {
            Arc::clone(&id)
        } else {
            self.shared.one(&package.pkg_path)
        };
        let names = (Id::of(&id), PkgPath::of(&path));
        if let Some(known) = self.known.get_mut(at) {
            *known = Some(names.clone());
        }
        names
    }

    /// What the package at `at` imports, by import path and by package
    /// path. Every package behind an import that has files for the
    /// compiler is due, also where the import comes to nothing.
    fn imports(&mut self, at: usize, id: &str) -> Edges {
        let loaded = self.loaded;
        let imports = loaded.imports.get(at).map_or(&[][..], Vec::as_slice);
        let mut by_import = Vec::with_capacity(imports.len());
        let mut by_path = Vec::with_capacity(imports.len());
        for import in imports {
            let Some(to) = loaded.packages.get(import.to) else {
                continue;
            };
            // A package without files for the compiler stands for
            // one that does not exist, but for `unsafe`.
            let missing = import.path != "unsafe" && to.compiled_go_files.is_empty();
            // go/packages leaves out what a package imports of
            // itself, so this is the package of files whose ID with
            // its file behind it is the ID of another package. gopls
            // takes that for an import of itself and passes over it.
            if !missing && to.id == id {
                continue;
            }
            // No edge to a package without a name, nor to one that
            // goes by another ID in the graph. It is made all the
            // same.
            let found = !missing && suffix(to) == Some("") && !to.name.is_empty();
            let target = found.then(|| self.names(import.to, to));
            // Most packages are imported by their path.
            let by_its_path = target.as_ref().filter(|_| import.path == to.pkg_path);
            let path = by_its_path.map(|(_, path)| ImportPath::of(path.text()));
            let path = path.unwrap_or_else(|| ImportPath::of(&self.shared.one(&import.path)));
            by_import.push(Import {
                path,
                to: target.as_ref().map(|(id, _)| id.clone()),
            });
            by_path.extend(target.map(|(id, path)| (path, id)));
            if !missing {
                self.due.push((import.to, false));
            }
        }
        // Of two imports of one package path the later counts.
        by_path.sort_by(|a, b| a.0.cmp(&b.0));
        by_path.dedup_by(|next, kept| {
            let same = next.0 == kept.0;
            if same {
                std::mem::swap(next, kept);
            }
            same
        });
        Edges { by_import, by_path }
    }

    /// Makes the package at `at` of the load, unless it is made or
    /// the graph cannot take it: gopls's `buildMetadata`.
    fn make(&mut self, at: usize, standalone: bool) {
        let loaded = self.loaded;
        let Some(package) = loaded.packages.get(at) else {
            return;
        };
        // A package is looked at once, whoever imports it.
        let again = self
            .seen
            .get_mut(at)
            .is_some_and(|seen| std::mem::replace(seen, true));
        let Some(suffix) = suffix(package).filter(|_| !again) else {
            return;
        };
        let (id, pkg_path) = if suffix.is_empty() {
            self.names(at, package)
        } else {
            let id = Id::from(format!("{}{suffix}", package.id).as_str());
            // gopls has the package of this ID already, and does
            // not look at what this one imports.
            if self.renamed.contains(&id) {
                return;
            }
            self.renamed.push(id.clone());
            let path = format!("{}{suffix}", package.pkg_path);
            (id, PkgPath::from(path.as_str()))
        };
        let edges = self.imports(at, id.as_str());
        let other_files = self.shared.uris(&package.other_files);
        let assembly = package.other_files.iter().zip(&other_files);
        let assembly = assembly.filter(|(name, _)| name.strip_suffix(".s").is_some());
        let go_files = self.shared.uris(&package.go_files);
        // The compiler gets the Go files of most packages.
        let compiled_go_files = if package.compiled_go_files == package.go_files {
            go_files.clone()
        } else {
            self.shared.uris(&package.compiled_go_files)
        };
        let made = Package {
            id,
            pkg_path,
            name: package.name.clone(),
            go_files,
            compiled_go_files,
            ignored_files: self.shared.uris(&package.ignored_files),
            asm_files: assembly.map(|(_, uri)| uri.clone()).collect(),
            other_files,
            for_test: PkgPath::of(&self.shared.one(&package.for_test)),
            sizes: self.loaded.sizes,
            errors: package.errors.clone(),
            deps_by_imp_path: edges.by_import,
            deps_by_pkg_path: edges.by_path,
            module: package
                .module
                .as_ref()
                .map(|module| self.shared.module(module)),
            deps_errors: package.deps_errors.clone(),
            load_dir: Arc::clone(&self.load_dir),
            standalone,
        };
        if let Some(place) = self.made.get_mut(at) {
            *place = Some(made);
        }
    }

    /// Makes the package at `root` and all it imports.
    fn from(&mut self, root: usize, standalone: bool) {
        self.due.push((root, standalone));
        while let Some((at, standalone)) = self.due.pop() {
            self.make(at, standalone);
        }
    }
}

/// Whether `package`, which has Go files, is the program the `go`
/// command writes to run the tests of a package: its path ends in
/// `.test`, its name is `main`, and none of its Go files is in its
/// directory. gopls's `isTestMain`, which also asks for a directory:
/// every file is in the directory without a name.
fn is_test_main(package: &load::Package) -> bool {
    package.pkg_path.strip_suffix(".test").is_some()
        && package.name == "main"
        && !package
            .go_files
            .iter()
            .any(|file| in_dir(&package.dir, file))
}

/// The packages that were asked for, by their places in `loaded`. A
/// load of a file that is a program of its own takes the package of
/// that file alone, if the compiler gets a file of it, and fails when
/// the `go` command lists none or lists another package that is not
/// for a test.
fn asked(loaded: &Loaded, standalone: bool) -> Result<Vec<usize>, String> {
    if !standalone {
        return Ok(loaded.roots.clone());
    }
    let mut alone = None;
    for (&at, package) in loaded
        .roots
        .iter()
        .filter_map(|at| Some((at, loaded.packages.get(*at)?)))
    {
        if package.id == ARGUMENTS {
            alone = Some((at, package));
        } else if package.for_test.is_empty() && package.id.strip_suffix(".test").is_none() {
            let id = quote(&package.id);
            return Err(format!(
                "go/packages returned unexpected package {id} for standalone file"
            ));
        }
    }
    let Some((at, package)) = alone else {
        return Err("go/packages failed to return non-test standalone package".to_owned());
    };
    Ok(Vec::from_iter(
        (!package.compiled_go_files.is_empty()).then_some(at),
    ))
}

/// What becomes of one package that was asked for.
enum Fate {
    /// It goes into the graph, with what it imports.
    Kept,
    /// It is passed over.
    Skipped,
    /// It is the package `builtin`, with this one file.
    Builtin(String),
    /// It stands for a module that failed to load.
    Module(ModuleError),
    /// It ends the load before gopls logs it: its module has a name
    /// gopls does not take.
    Banned(String),
    /// It ends the load after gopls logged it: it is the package
    /// `builtin` with more or fewer files than one.
    Crowded(String),
}

/// What gopls does with `package`, one that was asked for.
fn fate(package: &load::Package, scope: &Scope<'_>) -> Fate {
    if let Some(module) = package
        .module
        .as_ref()
        .filter(|module| of_arguments(&module.path))
    {
        return Fate::Banned(format!(
            "load failed: module name in {} contains \"command-line-arguments\", which is disallowed",
            module.go_mod
        ));
    }
    // The `go` command names a package after a query for a module
    // that it cannot load, to hold the error.
    let query = scope
        .modules
        .iter()
        .find(|(query, _)| *query == package.pkg_path);
    if let Some((_, module)) = query.filter(|(_, module)| !module.is_empty()) {
        return Fate::Module(ModuleError {
            path: module.clone(),
            errors: package.errors.clone(),
        });
    }
    if package.go_files.is_empty() && package.compiled_go_files.is_empty() {
        return Fate::Skipped;
    }
    if package.pkg_path == "builtin" {
        return match package.go_files.as_slice() {
            [file] => Fate::Builtin(file.clone()),
            files => Fate::Crowded(format!(
                "only expected 1 file for builtin, got {}",
                files.len()
            )),
        };
    }
    // The filter leaves out a package without Go files.
    let left_out = |file: &String| scope.filter.leaves_out(&gopath::cleaned(file));
    let left_out = package.go_files.iter().all(left_out);
    if left_out || package.for_test == "builtin" || is_test_main(package) {
        return Fate::Skipped;
    }
    Fate::Kept
}

/// What gopls makes of the packages of `loaded`, a load for `scope`.
#[must_use]
pub fn build(loaded: &Loaded, scope: &Scope<'_>) -> Built {
    let mut built = Built {
        builtin: None,
        told: Vec::new(),
        outcome: Err(NOTHING.to_owned()),
    };
    let asked = match asked(loaded, scope.standalone) {
        Ok(asked) if asked.is_empty() => return built,
        Ok(asked) => asked,
        Err(error) => {
            built.outcome = Err(error);
            return built;
        }
    };
    let mut walk = Walk {
        loaded,
        load_dir: Arc::from(scope.dir),
        shared: Shared::sized(loaded),
        known: vec![None; loaded.packages.len()],
        seen: vec![false; loaded.packages.len()],
        made: vec![None; loaded.packages.len()],
        renamed: Vec::new(),
        due: Vec::new(),
    };
    let mut by_module: Vec<ModuleError> = Vec::new();
    for (at, package) in asked
        .into_iter()
        .filter_map(|at| Some((at, loaded.packages.get(at)?)))
    {
        let fate = fate(package, scope);
        if !matches!(fate, Fate::Module(_) | Fate::Banned(_)) {
            built.told.push(at);
        }
        match fate {
            Fate::Kept => walk.from(at, scope.standalone),
            Fate::Skipped => {}
            Fate::Builtin(file) => built.builtin = Some(file),
            // The last errors of a module count, and a package
            // without any says nothing of its module.
            Fate::Module(module) if module.errors.is_empty() => {}
            Fate::Module(module) => {
                by_module.retain(|known| known.path != module.path);
                by_module.push(module);
            }
            Fate::Banned(error) | Fate::Crowded(error) => {
                built.outcome = Err(error);
                return built;
            }
        }
    }
    // A file behind an ID can put it at another place.
    let mut packages: Vec<Package> = walk.made.into_iter().flatten().collect();
    packages.sort_by(|a, b| a.id.cmp(&b.id));
    by_module.sort_by(|a, b| a.path.cmp(&b.path));
    let module_errors = (!by_module.is_empty()).then_some(ModuleErrors { by_module });
    built.outcome = Ok(Found {
        packages,
        module_errors,
    });
    built
}
