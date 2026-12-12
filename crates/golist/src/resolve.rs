//! The first walk over the imports: Go's module loader, which decides
//! what every import path resolves to.
//!
//! The `go` command walks the imports twice. This walk reads imports
//! with a reader that knows little of Go, and from it comes the set of
//! packages that exist at all: the second walk, which reads the packages
//! for good, can only reach what this one has found, or what is in the
//! standard library.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem::take;

use gobuild::{DirImports, ScanFault};
use gopath::join;

use super::files::Files;
use super::gopathfind;
use super::gopathmode;
use super::importer::Chains;
use super::locate::{locate, missing_text};
use super::modpath::check_import_path;
use super::needs::Step;
use super::package::{Loading, Owner};
use super::paths::{has_path_prefix, in_dir, is_standard_import_path};
use super::session::Session;
use super::tidy::{check_requirements, check_workspace};

/// Why the module loader has no package for an import path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The directory has no Go files for the build. The second walk
    /// says so in its own words.
    NoGo,
    /// Any other error, in Go's words.
    Text(Box<str>),
    /// `go.sum` has no line for a module that the package may be in.
    /// The `go` command says so in an error of the package, and only
    /// where the second walk asks for the package. There the listing is
    /// left to it.
    Sums,
    /// The graph of a workspace has a `go.mod` file that the `go`
    /// command cannot get, and the import needs the graph. The `go`
    /// command gives the package the error of the graph, in words that
    /// are not built here, and only where the second walk asks for the
    /// package. There the listing is left to it.
    Unreachable,
}

/// What the module loader found for an import path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The directory of the package, or nothing where it has none.
    pub dir: Option<Box<str>>,
    /// The module the package is in.
    pub owner: Owner,
    /// Why there is no package.
    pub refusal: Option<Refusal>,
}

impl Found {
    /// No package, for the reason `text`.
    pub(crate) fn refused(text: String) -> Self {
        Self {
            refusal: Some(Refusal::Text(text.into())),
            ..Self::default()
        }
    }
}

/// What a package imports, as the module loader resolved the paths.
#[derive(Debug, Default)]
pub struct Edges {
    /// What its files import.
    pub imports: Vec<Box<str>>,
    /// What its test files import, where the module loader followed
    /// them: for a package of the command line that is asked for with
    /// its tests.
    pub test_imports: Vec<Box<str>>,
}

/// What an import path resolves to for the second walk: Go's
/// `modload.Lookup`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    /// The path of the package, which differs from the import path for
    /// a package the standard library vendors.
    pub path: Box<str>,
    /// What is there.
    pub found: Found,
}

/// The packages the module loader found, by import path.
#[derive(Debug, Default)]
pub struct Graph {
    /// What each path resolved to.
    found: HashMap<Box<str>, Found>,
    /// What each package that was found imports.
    edges: HashMap<Box<str>, Edges>,
}

/// Whether the module loader passes over an import: `C` and the paths
/// of App Engine.
fn is_passed_over(path: &str) -> bool {
    path == "C"
        || ["appengine", "appengine_internal"]
            .iter()
            .any(|name| has_path_prefix(path, name))
}

/// Go's `stdVendor`: the path that the import `path` of the standard
/// package `parent` stands for.
pub fn std_vendor<F: Files>(
    session: &mut Session<'_, F>,
    parent: &str,
    path: &str,
) -> Step<String> {
    if is_standard_import_path(path) {
        return Ok(path.into());
    }
    let vendor = if has_path_prefix(parent, "cmd") {
        "cmd/vendor"
    } else {
        "vendor"
    };
    let vendored = join(vendor, path);
    let is_there = session.exists(&join(&session.goroot_src, &vendored))?;
    Ok(if is_there { vendored } else { path.into() })
}

/// The import paths `raw` that the module loader follows.
fn followed(raw: &[&[u8]]) -> Vec<Box<str>> {
    // A path that is no UTF-8 is no path a package can be asked for.
    let paths = raw.iter().filter_map(|raw| str::from_utf8(raw).ok());
    let imports = paths.filter(|path| !is_passed_over(path));
    imports.map(Box::from).collect()
}

/// The imports of the package `path` of the standard library as the
/// module loader resolves them: the library keeps copies of other
/// modules, and imports those.
fn vendored<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    imports: &mut [Box<str>],
) -> Step<()> {
    for import in imports {
        *import = std_vendor(session, path, import)?.into();
    }
    Ok(())
}

/// What the files of the package `path` in `found` import. The imports
/// of its tests are read only with `with_tests`: Go follows those for a
/// package of the command line when it is asked with `-test`. A
/// directory that cannot be scanned is refused.
fn imports_of<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    found: &mut Found,
    with_tests: bool,
) -> Step<Edges> {
    let Some(dir) = found.dir.clone() else {
        return Ok(Edges::default());
    };
    let is_std = is_standard_import_path(path) && in_dir(&dir, &session.goroot_src).is_some();
    let context = session.request.context;
    let Some(scanned) = session.tree.scan(&dir)? else {
        return Ok(Edges::default());
    };
    let scan = match DirImports::scan(context, scanned.flavour(), &dir, &scanned.scanned) {
        Ok(scan) => scan,
        Err(fault) => {
            found.refusal = Some(match fault {
                ScanFault::NoGo => Refusal::NoGo,
                ScanFault::Unread(text) => Refusal::Text(text),
            });
            return Ok(Edges::default());
        }
    };
    let of_tests: &[&[u8]] = if with_tests { &scan.test_imports } else { &[] };
    let mut edges = Edges {
        imports: followed(&scan.imports),
        test_imports: followed(of_tests),
    };
    if is_std {
        vendored(session, path, &mut edges.imports)?;
        vendored(session, path, &mut edges.test_imports)?;
    }
    Ok(edges)
}

/// The first walk: resolves `roots` and everything they import, and
/// with `with_tests` what their tests import.
pub fn resolve<F: Files>(
    session: &mut Session<'_, F>,
    roots: &[Box<str>],
    with_tests: bool,
) -> Step<Graph> {
    let mut graph = Graph::default();
    let tested: HashSet<&str> = if with_tests {
        roots.iter().map(|root| &**root).collect()
    } else {
        HashSet::new()
    };
    let mut missing: Vec<Box<str>> = Vec::new();
    let mut pending: Vec<Box<str>> = roots.iter().rev().cloned().collect();
    while let Some(path) = pending.pop() {
        if graph.found.contains_key(&path) {
            continue;
        }
        let located = locate(session, &path)?;
        if located.is_none() {
            missing.push(path.clone());
        }
        let mut found = located.unwrap_or_default();
        let with_tests = tested.contains(&*path);
        let edges = imports_of(session, &path, &mut found, with_tests)?;
        pending.extend(edges.imports.iter().cloned());
        pending.extend(edges.test_imports.iter().cloned());
        graph.found.insert(path.clone(), found);
        graph.edges.insert(path, edges);
    }
    graph.refuse_missing(session, roots, &missing);
    if session.mains.is_workspace() {
        check_workspace(session, &mut graph)?;
    } else {
        check_requirements(session, &mut graph, roots)?;
    }
    Ok(graph)
}

/// What the import `path` of the package `parent`, or of the command
/// line, resolves to: after the first walk Go's `modload.Lookup` over
/// what it found, `graph`, and without modules a search of GOROOT and
/// GOPATH.
pub fn lookup<F: Files>(
    session: &mut Session<'_, F>,
    graph: Option<&Graph>,
    parent: Option<&Loading>,
    path: &str,
) -> Step<Lookup> {
    let Some(graph) = graph else {
        return gopathmode::lookup(session, parent, path);
    };
    let resolved = match parent.filter(|parent| parent.standard) {
        Some(parent) => std_vendor(session, &parent.public.import_path, path)?,
        None => path.into(),
    };
    if let Some(found) = graph.found.get(resolved.as_str()) {
        return Ok(Lookup {
            path: resolved.into(),
            found: found.clone(),
        });
    }
    let Some(dir) = session.standard_dir(&resolved)? else {
        return Ok(Lookup {
            path: path.into(),
            found: Found::refused("cannot find package".into()),
        });
    };
    Ok(Lookup {
        path: resolved.into(),
        found: Found {
            dir: Some(dir.into()),
            ..Found::default()
        },
    })
}

/// Go's `Resolve`: the imports of the tests of `package` as the paths
/// of the packages they name, sorted and each once.
pub fn resolve_tests<F: Files>(
    session: &mut Session<'_, F>,
    graph: Option<&Graph>,
    package: &mut Loading,
) -> Step<()> {
    let tests = take(&mut package.public.test_imports);
    let xtests = take(&mut package.public.xtest_imports);
    package.public.test_imports = resolved(session, graph, package, tests)?;
    package.public.xtest_imports = resolved(session, graph, package, xtests)?;
    Ok(())
}

/// The imports `written` of the tests of `package` as the paths of the
/// packages they name, sorted and each once.
fn resolved<F: Files>(
    session: &mut Session<'_, F>,
    graph: Option<&Graph>,
    package: &Loading,
    written: Vec<Box<str>>,
) -> Step<Vec<Box<str>>> {
    let mut paths = BTreeSet::new();
    for path in written {
        if graph.is_none() {
            // Without modules a path that names a directory stays as
            // it is written.
            paths.insert(gopathfind::resolve_import_path(session, package, &path)?.into());
            continue;
        }
        let found = lookup(session, graph, Some(package), &path)?;
        let is_refused = found.found.refusal.is_some();
        paths.insert(if is_refused { path } else { found.path });
    }
    Ok(paths.into_iter().collect())
}

impl Graph {
    /// Gives each package of `missing`, which no module has, Go's error
    /// for it. The error names the main module that imports the
    /// package, which is known now that the walk from `roots` is done.
    fn refuse_missing<F: Files>(
        &mut self,
        session: &Session<'_, F>,
        roots: &[Box<str>],
        missing: &[Box<str>],
    ) {
        if missing.is_empty() {
            return;
        }
        let chains = Chains::walk(self, roots);
        let importers: Vec<Option<usize>> =
            missing.iter().map(|path| chains.importer(path)).collect();
        for (path, importer) in missing.iter().zip(importers) {
            let text = missing_text(session, path, importer);
            self.found.insert(path.clone(), Found::refused(text));
        }
    }

    /// Whether the walk has an error for a package that is in no
    /// module. For such a package the `go` command reads the graph of
    /// all `go.mod` files when the walk is done, to know which lines of
    /// `go.sum` to keep: Go's `keepSums`.
    pub(crate) fn has_stray(&self) -> bool {
        self.found.iter().any(|(path, found)| {
            found.owner == Owner::None && found.refusal.is_some() && check_import_path(path).is_ok()
        })
    }

    /// Gives the package `path` the error `text` of the module loader.
    /// Its directory stays, so the second walk reads the package and
    /// shows this error where the directory has none of its own.
    pub(crate) fn refuse(&mut self, path: &str, text: String) {
        if let Some(found) = self.found.get_mut(path) {
            found.refusal = Some(Refusal::Text(text.into()));
        }
    }

    /// Whether the walk found a package in a module of the module
    /// cache.
    pub(crate) fn has_required(&self) -> bool {
        self.found
            .values()
            .any(|found| matches!(found.owner, Owner::Required(_)))
    }

    /// Whether the walk found a package in a module.
    pub(crate) fn has_owned(&self) -> bool {
        self.found.values().any(|found| found.owner != Owner::None)
    }

    /// The module that the module loader found the package `path` in.
    pub(crate) fn owner(&self, path: &str) -> Owner {
        self.found
            .get(path)
            .map_or(Owner::None, |found| found.owner)
    }

    /// The packages that were found, each with its module.
    pub(crate) fn owners(&self) -> impl Iterator<Item = (&str, Owner)> {
        let found = self.found.iter();
        found.map(|(path, found)| (&**path, found.owner))
    }

    /// What the package `path` imports.
    pub(crate) fn edges(&self, path: &str) -> Option<&Edges> {
        self.edges.get(path)
    }
}
