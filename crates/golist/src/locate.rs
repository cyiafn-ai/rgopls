//! Where the package of an import path is: Go's `importFromModules`.
//!
//! The main modules and the modules that a main module which is alone
//! requires are asked first, each module whose path starts the import
//! path. Only when none of them has the package is the graph of all
//! `go.mod` files read, and the modules it selects are asked. In a
//! workspace that is every module but the main ones. A main module
//! older than Go 1.17 has the graph from the start, so the modules it
//! selects are asked at once, and one that the main module does not
//! name can make an import ambiguous.

use std::cmp::Ordering;
use std::rc::Rc;

use gopath::{is_abs, join};
use gosyntax::literal::quote;

use super::files::Files;
use super::gomod::Module;
use super::modcache::Release;
use super::modgraph::Graph as ModuleGraph;
use super::modpath::{check_import_path, is_module_path};
use super::modules::{Trouble, fetch, graph as module_graph, graph_first, summary};
use super::needs::{NeedsGo, Step};
use super::package::Owner;
use super::paths::{is_local_import, is_standard_import_path};
use super::replace::is_zero_pseudo;
use super::resolve::{Found, Refusal};
use super::session::Session;
use gover::{is_toolchain, mod_compare};

/// The error for an import path that is no package path at all.
fn refuse_shape(path: &str) -> Option<String> {
    let quoted = quote(path);
    if path.contains('@') {
        Some(format!("import path {quoted} should not have @version"))
    } else if is_local_import(path) {
        Some(format!(
            "{quoted} is relative, but relative import paths are not supported in module mode"
        ))
    } else if is_abs(path) {
        Some(format!(
            "{quoted} is not a package path; see 'go help packages'"
        ))
    } else if matches!(path, "std" | "cmd" | "tool" | "work" | "all") {
        Some(format!(
            "{quoted} is not an importable package; see 'go help packages'"
        ))
    } else {
        None
    }
}

/// A module that has the package of an import path.
enum Holder {
    /// A main module, by its place among them.
    Main(usize),
    /// A module of the module cache.
    Cached(Release),
}

/// A place where the package of an import path was found.
struct Hit {
    /// The module.
    holder: Holder,
    /// The directory of the package.
    dir: String,
}

impl Hit {
    /// The line of Go's `AmbiguousImportError` for this place. A main
    /// module, one of `mains`, has no version to show.
    fn line(&self, mains: &[Module]) -> String {
        match &self.holder {
            Holder::Main(place) => {
                let path = mains.get(*place).map_or("", |module| &*module.path);
                format!("{path} ({})", self.dir)
            }
            Holder::Cached(release) => {
                format!("{} {} ({})", release.path, release.version, self.dir)
            }
        }
    }
}

/// What one pass over the modules that may hold a package found.
#[derive(Default)]
struct Search {
    /// The places with the package, the longest module path first.
    hits: Vec<Hit>,
    /// Whether `go.sum` has no line for a module that may hold the
    /// package.
    lacks_sum: bool,
}

impl Search {
    /// Asks the main module at `place` for the package `path`. `Err` is
    /// the answer where the search ends here.
    fn ask_main<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        place: usize,
        path: &str,
    ) -> Step<Result<(), Found>> {
        let Some(found) = session.dir_in_main(place, path)? else {
            return Ok(Ok(()));
        };
        if !found.has_go && session.tree.is_under_file(&found.dir)? {
            // Go asks the directory for its files, and an answer other
            // than that nothing is there ends the search.
            let text = format!("open {}: not a directory", found.dir);
            return Ok(Err(Found::refused(text)));
        }
        if found.has_go {
            let (holder, dir) = (Holder::Main(place), found.dir);
            self.hits.push(Hit { holder, dir });
        }
        Ok(Ok(()))
    }

    /// Asks the module `release` for the package `path`. `Err` is the
    /// answer where the search ends here.
    fn ask<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        path: &str,
        release: Release,
    ) -> Step<Result<(), Found>> {
        match fetch(session, &release)? {
            Err(Trouble::Sum) => self.lacks_sum = true,
            Err(trouble @ (Trouble::Unreachable | Trouble::Download | Trouble::TooNew)) => {
                return Ok(Err(owed(session, trouble)));
            }
            Ok(root) => {
                let held = session.dir_in(path, &release.path, &root)?;
                let dir = held.filter(|held| held.has_go).map(|held| held.dir);
                let holder = Holder::Cached(release);
                self.hits.extend(dir.map(|dir| Hit { holder, dir }));
            }
        }
        Ok(Ok(()))
    }
}

/// One pass of Go's `importFromModules` over the modules whose path
/// starts the import path `path`, the longest module path first. The
/// version of a module that is no main module is the one the main
/// module requires, or with `graph` the one the graph selects. `Err` is the answer where the
/// pass ends early.
fn search<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    graph: Option<&ModuleGraph>,
) -> Step<Result<Search, Found>> {
    let mut search = Search::default();
    let mut prefix = path;
    loop {
        let asked = if let Some(place) = session.mains.of_path(prefix) {
            search.ask_main(session, place, path)?
        } else {
            let version = match graph {
                _ if is_toolchain(prefix) => None,
                None => session.modules.root_version(prefix),
                Some(graph) => graph.selected(prefix),
            };
            let release = version.map(|version| Release::new(prefix, version));
            release.map_or(Ok(Ok(())), |release| search.ask(session, path, release))?
        };
        if let Err(found) = asked {
            return Ok(Err(found));
        }
        let Some((shorter, _)) = prefix.rsplit_once('/') else {
            return Ok(Ok(search));
        };
        prefix = shorter;
    }
}

/// The answer for a package whose module is in trouble that the `go`
/// command answers with an error of the package. Where it would
/// download a module, what it then finds is unknown, so the listing is
/// left to it once the walk is done, whether the error would show or
/// not. A line that `go.sum` lacks changes nothing but the error, and
/// neither does a graph with a file that the `go` command cannot get.
fn owed<F: Files>(session: &mut Session<'_, F>, trouble: Trouble) -> Found {
    let refusal = match trouble {
        Trouble::Sum => Refusal::Sums,
        Trouble::Unreachable => Refusal::Unreachable,
        Trouble::Download | Trouble::TooNew => {
            session.modules.owe(trouble);
            Refusal::Text("".into())
        }
    };
    Found {
        refusal: Some(refusal),
        ..Found::default()
    }
}

/// Go's `queryImport` as far as it looks into what `replace` lines put
/// in the place of modules: the error for the package `path`, which no
/// module of `graph` has, where a module that is replaced and that the
/// graph does not take at so high a version could have it. The longest
/// such module path with the package is named. Where none has it and no
/// server could have the path either, the error names the longest. A
/// version of the module cache in the place of a module is fetched as
/// the `go` command fetches it, and trouble with it is the answer.
fn in_replacement<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    graph: Option<&ModuleGraph>,
) -> Step<Option<Found>> {
    let mut holders = session.mains.replacements.holders(path);
    holders.retain(|release| {
        let selected = match graph {
            Some(graph) => graph.selected(&release.path),
            None => session
                .mains
                .vendor
                .used()
                .and_then(|vendored| vendored.selected(&release.path)),
        };
        selected.is_none_or(|selected| {
            mod_compare(&release.path, selected, &release.version) == Ordering::Less
        })
    });
    for release in &holders {
        let root = match fetch(session, release)? {
            Ok(root) => root,
            Err(trouble) => return Ok(Some(owed(session, trouble))),
        };
        let held = session.dir_in(path, &release.path, &root)?;
        let provides = held.is_some_and(|held| held.has_go);
        if provides && session.mains.vendor.used().is_some() {
            // With -mod=vendor Go's `queryImport` adds the module to the
            // requirements: a module that is alone wants `go.mod`
            // changed, and a workspace makes the `go` command panic.
            return Err(if session.mains.is_workspace() {
                NeedsGo::WorkStops
            } else {
                NeedsGo::Stops
            });
        }
        if provides {
            let module = &release.path;
            let version = &release.version;
            let at = if is_zero_pseudo(version) {
                String::new()
            } else {
                format!("@{version}")
            };
            return Ok(Some(Found::refused(format!(
                "module {module} provides package {path} and is replaced but not required; \
                 to add it:\n\tgo get {module}{at}"
            ))));
        }
    }
    let Some(longest) = holders.first().filter(|_| !is_module_path(path)) else {
        return Ok(None);
    };
    let target = session.mains.replacements.of(longest);
    let shown = target.ok_or(NeedsGo::Internal)?.shown();
    Ok(Some(Found::refused(format!(
        "module {}@latest found ({}, replaced by {shown}), but does not contain package {path}",
        longest.path, longest.version
    ))))
}

/// The answer for the package `path` that no module of `graph` has,
/// or `None` where the words of the error wait for the end of the
/// walk. Where the `go` command builds from the vendor directory,
/// `graph` is `None`: the modules that the main modules require and
/// those of `vendor/modules.txt` are the graph.
fn missing<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    graph: Option<&ModuleGraph>,
) -> Step<Option<Found>> {
    if let Some(found) = in_replacement(session, path, graph)? {
        return Ok(Some(found));
    }
    if is_standard_import_path(path) {
        return Ok(Some(Found::refused(format!(
            "package {path} is not in std ({})",
            join(&session.goroot_src, path)
        ))));
    }
    let Some((mode, reason)) = session.mains.vendor.reason() else {
        return Ok(None);
    };
    Ok(Some(Found::refused(format!(
        "cannot find module providing package {path}: \
         import lookup disabled by -mod={mode}\n\t({reason})"
    ))))
}

/// Go's `ImportMissingError` for the package `path` that no module has
/// and that a package of the main module at `importer` imports, or
/// with `None` no package of a main module. The `go` command says how
/// to add a module for it, in the directory of the module that needs
/// it where that is not the one the command runs in.
pub fn missing_text<F: Files>(
    session: &Session<'_, F>,
    path: &str,
    importer: Option<usize>,
) -> String {
    let mains = &session.mains;
    let elsewhere = importer.filter(|place| Some(*place) != mains.at_cwd);
    let root = elsewhere.and_then(|place| mains.modules.get(place));
    let go_there = root.map_or_else(String::new, |module| format!("cd {}\n\t", module.root));
    format!("no required module provides package {path}; to add it:\n\t{go_there}go get {path}")
}

/// The package that the one place `hit` holds. The `go` command reads
/// the `go.mod` file of its module now, for the Go version to build the
/// package with.
fn held<F: Files>(session: &mut Session<'_, F>, hit: Hit) -> Step<Found> {
    let owner = match &hit.holder {
        Holder::Main(place) => Owner::Main(*place),
        Holder::Cached(release) => {
            if let Err(trouble) = summary(session, release)? {
                return Ok(owed(session, trouble));
            }
            Owner::Required(session.modules.used(release))
        }
    };
    Ok(Found {
        dir: Some(hit.dir.into()),
        owner,
        refusal: None,
    })
}

/// Go's `importFromModules`: where the package `path` is. The main
/// modules and the modules they require are asked first. Only when none
/// of them has the package is the graph of all `go.mod` files read,
/// unless the `go` command has read it before any package.
/// There is `None` for a package that no module has, where the words
/// of Go's error name the module that imports it: [`missing_text`]
/// has them once the walk is done.
pub fn locate<F: Files>(session: &mut Session<'_, F>, path: &str) -> Step<Option<Found>> {
    if let Some(text) = refuse_shape(path) {
        return Ok(Some(Found::refused(text)));
    }
    if path == "C" {
        return Ok(Some(Found::default()));
    }
    if let Err(text) = check_import_path(path) {
        return Ok(Some(Found::refused(text)));
    }
    let standard = session.standard_dir(path)?;
    if session.mains.vendor.used().is_some() {
        return vendored(session, path, standard);
    }
    let mut graph: Option<Rc<ModuleGraph>> = graph_first(session)?;
    loop {
        let mut search = match search(session, path, graph.as_deref())? {
            Ok(search) => search,
            Err(found) => return Ok(Some(found)),
        };
        let places = search.hits.len() + usize::from(standard.is_some());
        if places > 1 {
            // Go names the shortest module path first, and the standard
            // library, which has no module, last.
            let mains = &session.mains.modules;
            let lines = search.hits.iter().rev().map(|hit| hit.line(mains));
            let standard = standard.iter().map(|dir| format!(" ({dir})"));
            let lines: Vec<String> = lines.chain(standard).collect();
            return Ok(Some(Found::refused(format!(
                "ambiguous import: found package {path} in multiple modules:\n\t{}",
                lines.join("\n\t")
            ))));
        }
        if search.lacks_sum {
            return Ok(Some(owed(session, Trouble::Sum)));
        }
        if let Some(dir) = standard {
            return Ok(Some(Found {
                dir: Some(dir.into()),
                ..Found::default()
            }));
        }
        if let Some(hit) = search.hits.pop() {
            return held(session, hit).map(Some);
        }
        if let Some(graph) = &graph {
            return missing(session, path, Some(graph));
        }
        let read = module_graph(session)?;
        if let Some(trouble) = read.trouble() {
            return Ok(Some(owed(session, trouble)));
        }
        graph = Some(read);
    }
}

/// Go's `importFromModules` where the `go` command builds from the
/// vendor directory of the main module: the package `path` is in the
/// standard library, at `standard`, in the main module, or in the
/// vendor directory, and no module of the module cache is asked.
fn vendored<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    standard: Option<String>,
) -> Step<Option<Found>> {
    let mut places: Vec<(Owner, String)> =
        standard.into_iter().map(|dir| (Owner::None, dir)).collect();
    let mut refused = None;
    for place in 0..session.mains.modules.len() {
        let Some(found) = session.dir_in_main(place, path)? else {
            continue;
        };
        if found.has_go {
            places.push((Owner::Main(place), found.dir));
        } else if refused.is_none() && session.tree.is_under_file(&found.dir)? {
            refused = Some(format!("open {}: not a directory", found.dir));
        }
    }
    let dir = join(&session.mains.vendor_dir()?, path);
    if session.has_go(&dir)? {
        let vendored = session.mains.vendor.used().ok_or(NeedsGo::Internal)?;
        let command = if vendored.for_workspace() {
            "work"
        } else {
            "mod"
        };
        if vendored.takes(path) {
            let module = vendored.module_of(path).cloned();
            let owner = module.map_or(Owner::None, |module| {
                Owner::Required(session.modules.used(&module))
            });
            places.push((owner, dir));
        } else {
            session.unlisted += 1;
            let warnings = &mut session.warnings;
            warnings.push_str("go: ignoring package ");
            warnings.push_str(path);
            warnings.push_str(
                " which exists in the vendor directory but is missing from vendor/modules.txt. \
                 To sync the vendor directory run go ",
            );
            warnings.push_str(command);
            warnings.push_str(" vendor.\n");
        }
    }
    if places.len() > 1 {
        let dirs: Vec<&str> = places.iter().map(|(_, dir)| dir.as_str()).collect();
        return Ok(Some(Found::refused(format!(
            "ambiguous import: found package {path} in multiple directories:\n\t{}",
            dirs.join("\n\t")
        ))));
    }
    if let Some(text) = refused {
        return Ok(Some(Found::refused(text)));
    }
    match places.pop() {
        Some((owner, dir)) => Ok(Some(Found {
            dir: Some(dir.into()),
            owner,
            refusal: None,
        })),
        None => missing(session, path, None),
    }
}
