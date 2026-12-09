//! Where the package of an import path is: Go's `importFromModules`.
//!
//! The main module and the modules it requires are asked first, each
//! module whose path starts the import path. Only when none of them has
//! the package is the graph of all `go.mod` files read, and the modules
//! it selects are asked.

use std::rc::Rc;

use gopath::{is_abs, join};
use gosyntax::literal::quote;

use super::files::Files;
use super::gover::is_toolchain;
use super::modcache::Release;
use super::modgraph::Graph as ModuleGraph;
use super::modpath::check_import_path;
use super::modules::{Trouble, fetch, graph as module_graph, summary};
use super::needs::Step;
use super::package::Owner;
use super::paths::{is_local_import, is_standard_import_path};
use super::resolve::{Found, Refusal};
use super::session::Session;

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

/// A place where the package of an import path was found.
struct Hit {
    /// The module, or `None` for the main module.
    release: Option<Release>,
    /// The directory of the package.
    dir: String,
}

impl Hit {
    /// The line of Go's `AmbiguousImportError` for this place. The main
    /// module, whose path is `main`, has no version to show.
    fn line(&self, main: &str) -> String {
        self.release.as_ref().map_or_else(
            || format!("{main} ({})", self.dir),
            |release| format!("{} {} ({})", release.path, release.version, self.dir),
        )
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
    /// Asks the main module for the package `path`. `Err` is the answer
    /// where the search ends here.
    fn ask_main<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        path: &str,
    ) -> Step<Result<(), Found>> {
        let Some(found) = session.dir_in_module(path)? else {
            return Ok(Ok(()));
        };
        if !found.has_go && session.tree.is_under_file(&found.dir)? {
            // Go asks the directory for its files, and an answer other
            // than that nothing is there ends the search.
            let text = format!("open {}: not a directory", found.dir);
            return Ok(Err(Found::refused(text)));
        }
        if found.has_go {
            let (release, dir) = (None, found.dir);
            self.hits.push(Hit { release, dir });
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
            Err(trouble @ (Trouble::Download | Trouble::TooNew)) => {
                return Ok(Err(owed(session, trouble)));
            }
            Ok(root) => {
                let held = session.dir_in(path, &release.path, &root)?;
                let dir = held.filter(|held| held.has_go).map(|held| held.dir);
                let release = Some(release);
                self.hits.extend(dir.map(|dir| Hit { release, dir }));
            }
        }
        Ok(Ok(()))
    }
}

/// One pass of Go's `importFromModules` over the modules whose path
/// starts the import path `path`, the longest module path first. The
/// version of a module is the one the main module requires, or with
/// `graph` the one the graph selects. `Err` is the answer where the
/// pass ends early.
fn search<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    graph: Option<&ModuleGraph>,
) -> Step<Result<Search, Found>> {
    let mut search = Search::default();
    let mut prefix = path;
    loop {
        let asked = if prefix == &*session.main()?.path {
            search.ask_main(session, path)?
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
/// not. A line that `go.sum` lacks changes nothing but the error.
fn owed<F: Files>(session: &mut Session<'_, F>, trouble: Trouble) -> Found {
    let refusal = match trouble {
        Trouble::Sum => Refusal::Sums,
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

/// The error for a package that no module has.
fn missing<F: Files>(session: &Session<'_, F>, path: &str) -> Step<String> {
    if is_standard_import_path(path) {
        return Ok(format!(
            "package {path} is not in std ({})",
            join(&session.goroot_src, path)
        ));
    }
    let reason = session.main()?.build_mod_reason.as_deref();
    Ok(reason.map_or_else(
        || format!("no required module provides package {path}; to add it:\n\tgo get {path}"),
        |reason| {
            format!(
                "cannot find module providing package {path}: \
                 import lookup disabled by -mod=readonly\n\t({reason})"
            )
        },
    ))
}

/// The package that the one place `hit` holds. The `go` command reads
/// the `go.mod` file of its module now, for the Go version to build the
/// package with.
fn held<F: Files>(session: &mut Session<'_, F>, hit: Hit) -> Step<Found> {
    let owner = match &hit.release {
        None => Owner::Main,
        Some(release) => {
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
/// module and the modules it requires are asked first. Only when none
/// of them has the package is the graph of all `go.mod` files read.
pub fn locate<F: Files>(session: &mut Session<'_, F>, path: &str) -> Step<Found> {
    if let Some(text) = refuse_shape(path) {
        return Ok(Found::refused(text));
    }
    if path == "C" {
        return Ok(Found::default());
    }
    if let Err(text) = check_import_path(path) {
        return Ok(Found::refused(text));
    }
    let standard = session.standard_dir(path)?;
    let mut graph: Option<Rc<ModuleGraph>> = None;
    loop {
        let mut search = match search(session, path, graph.as_deref())? {
            Ok(search) => search,
            Err(found) => return Ok(found),
        };
        let places = search.hits.len() + usize::from(standard.is_some());
        if places > 1 {
            // Go names the shortest module path first, and the standard
            // library, which has no module, last.
            let main = &session.main()?.path;
            let lines = search.hits.iter().rev().map(|hit| hit.line(main));
            let standard = standard.iter().map(|dir| format!(" ({dir})"));
            let lines: Vec<String> = lines.chain(standard).collect();
            return Ok(Found::refused(format!(
                "ambiguous import: found package {path} in multiple modules:\n\t{}",
                lines.join("\n\t")
            )));
        }
        if search.lacks_sum {
            return Ok(owed(session, Trouble::Sum));
        }
        if let Some(dir) = standard {
            return Ok(Found {
                dir: Some(dir.into()),
                ..Found::default()
            });
        }
        if let Some(hit) = search.hits.pop() {
            return held(session, hit);
        }
        if graph.is_some() {
            return Ok(Found::refused(missing(session, path)?));
        }
        let read = module_graph(session)?;
        if let Some(trouble) = read.trouble() {
            return Ok(owed(session, trouble));
        }
        graph = Some(read);
    }
}
