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
use gopath::{is_abs, join};
use gosyntax::literal::quote;

use super::files::Files;
use super::modpath::check_import_path;
use super::needs::Step;
use super::package::Loading;
use super::paths::{has_path_prefix, in_dir, is_local_import, is_standard_import_path};
use super::session::Session;

/// Why the module loader has no package for an import path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The directory has no Go files for the build. The second walk
    /// says so in its own words.
    NoGo,
    /// Any other error, in Go's words.
    Text(Box<str>),
}

/// What the module loader found for an import path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The directory of the package, or nothing where it has none.
    pub dir: Option<Box<str>>,
    /// Whether the package is in the main module.
    pub is_main: bool,
    /// Why there is no package.
    pub refusal: Option<Refusal>,
}

impl Found {
    /// No package, for the reason `text`.
    fn refused(text: String) -> Self {
        Self {
            refusal: Some(Refusal::Text(text.into())),
            ..Self::default()
        }
    }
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
}

/// Whether the module loader passes over an import: `C` and the paths
/// of App Engine.
fn is_passed_over(path: &str) -> bool {
    path == "C"
        || ["appengine", "appengine_internal"]
            .iter()
            .any(|name| has_path_prefix(path, name))
}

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

/// Go's `importFromModules` for a main module that requires nothing:
/// where the package `path` is.
fn locate<F: Files>(session: &mut Session<'_, F>, path: &str) -> Step<Found> {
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
    let ours = session.dir_in_module(path)?;
    if let Some(found) = &ours
        && !found.has_go
        && session.tree.is_under_file(&found.dir)?
    {
        // Go asks the directory for its files, and an answer other than
        // that nothing is there ends the search.
        let text = format!("open {}: not a directory", found.dir);
        return Ok(Found::refused(text));
    }
    let ours = ours.filter(|found| found.has_go).map(|found| found.dir);
    Ok(match (standard, ours) {
        (Some(standard), Some(ours)) => Found::refused(format!(
            "ambiguous import: found package {path} in multiple modules:\n\t{} ({ours})\n\t ({standard})",
            session.module.path
        )),
        (Some(dir), None) => Found {
            dir: Some(dir.into()),
            ..Found::default()
        },
        (None, Some(dir)) => Found {
            dir: Some(dir.into()),
            is_main: true,
            refusal: None,
        },
        (None, None) if is_standard_import_path(path) => Found::refused(format!(
            "package {path} is not in std ({})",
            join(&session.goroot_src, path)
        )),
        (None, None) => Found::refused(session.module.build_mod_reason.as_deref().map_or_else(
            || format!("no required module provides package {path}; to add it:\n\tgo get {path}"),
            |reason| {
                format!(
                    "cannot find module providing package {path}: \
                     import lookup disabled by -mod=readonly\n\t({reason})"
                )
            },
        )),
    })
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

/// What the files of the package `path` in `found` import, each path
/// as the module loader resolves it. The imports of its tests are among
/// them only with `with_tests`: Go follows those for a package of the
/// command line when it is asked with `-test`. A directory that cannot
/// be scanned is refused.
fn imports_of<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    found: &mut Found,
    with_tests: bool,
) -> Step<Vec<String>> {
    let Some(dir) = found.dir.clone() else {
        return Ok(Vec::new());
    };
    let is_std = is_standard_import_path(path) && in_dir(&dir, &session.goroot_src).is_some();
    let context = session.request.context;
    let Some(scanned) = session.tree.scan(&dir)? else {
        return Ok(Vec::new());
    };
    let raw = match DirImports::scan(context, scanned.flavour(), &dir, &scanned.scanned) {
        Ok(mut found) => {
            if with_tests {
                found.imports.append(&mut found.test_imports);
            }
            found.imports
        }
        Err(fault) => {
            found.refusal = Some(match fault {
                ScanFault::NoGo => Refusal::NoGo,
                ScanFault::Unread(text) => Refusal::Text(text),
            });
            return Ok(Vec::new());
        }
    };
    // A path that is no UTF-8 is no path a package can be asked for.
    let paths = raw.into_iter().filter_map(|raw| str::from_utf8(raw).ok());
    let imports = paths.filter(|path| !is_passed_over(path));
    let imports: Vec<String> = imports.map(str::to_owned).collect();
    if !is_std {
        return Ok(imports);
    }
    let vendored = imports.iter();
    vendored
        .map(|import| std_vendor(session, path, import))
        .collect()
}

/// The first walk: resolves `roots` and everything they import, and
/// with `-test` what their tests import.
pub fn resolve<F: Files>(session: &mut Session<'_, F>, roots: &[Box<str>]) -> Step<Graph> {
    let mut graph = Graph::default();
    let tested: HashSet<&str> = if session.request.tests {
        roots.iter().map(|root| &**root).collect()
    } else {
        HashSet::new()
    };
    let mut pending: Vec<String> = roots
        .iter()
        .rev()
        .map(|root| String::from(&**root))
        .collect();
    while let Some(path) = pending.pop() {
        if graph.found.contains_key(path.as_str()) {
            continue;
        }
        let mut found = locate(session, &path)?;
        let with_tests = tested.contains(path.as_str());
        let imports = imports_of(session, &path, &mut found, with_tests)?;
        graph.found.insert(path.into(), found);
        pending.extend(imports);
    }
    Ok(graph)
}

/// Go's `modload.Lookup`: what the import `path` of the package
/// `parent` resolves to after the first walk.
pub fn lookup<F: Files>(
    session: &mut Session<'_, F>,
    graph: &Graph,
    parent: Option<&str>,
    path: &str,
) -> Step<Lookup> {
    let resolved = match parent {
        Some(parent) => std_vendor(session, parent, path)?,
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
    graph: &Graph,
    package: &mut Loading,
) -> Step<()> {
    let parent = package.standard.then(|| package.public.import_path.clone());
    for written in [
        &mut package.public.test_imports,
        &mut package.public.xtest_imports,
    ] {
        let mut paths = BTreeSet::new();
        for path in take(written) {
            let found = lookup(session, graph, parent.as_deref(), &path)?;
            let is_refused = found.found.refusal.is_some();
            paths.insert(if is_refused { path } else { found.path });
        }
        *written = paths.into_iter().collect();
    }
    Ok(())
}

impl Graph {
    /// Whether the module loader found the package `path` in the main
    /// module.
    pub(crate) fn is_main(&self, path: &str) -> bool {
        self.found.get(path).is_some_and(|found| found.is_main)
    }
}
