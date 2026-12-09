//! Which packages of a graph are the user's own: gopls's
//! `computeWorkspacePackagesLocked`. Those are the packages gopls
//! diagnoses after every change and searches for the whole
//! workspace.

use std::collections::BTreeSet;

use protocol::{dir_path, path_of, uri_from_path};

use super::graph::Graph;
use super::names::{Id, PkgPath, Uri};
use super::package::{Package, of_arguments};
use crate::filters::Folder;
use crate::views::{Source, find_root, in_dir};

/// What of a view and its files says which packages are the user's
/// own.
#[derive(Debug)]
pub struct Bounds<'a, S> {
    /// The files of the session.
    pub source: &'a S,
    /// The URIs of the files an editor has open, as it wrote them.
    pub open: &'a [&'a str],
    /// The folder of the view with its filters.
    pub filter: &'a Folder,
    /// Whether the view finds its packages by modules: one of a
    /// `go.mod` file or of a `go.work` file.
    pub by_modules: bool,
    /// The setting `expandWorkspaceToModule`.
    pub expand: bool,
    /// The URIs of the `go.mod` files of the modules of the view.
    pub modules: &'a BTreeSet<String>,
}

/// The Go files of `package` and those the compiler gets.
fn sources(package: &Package) -> impl Iterator<Item = &Uri> {
    let compiled = package.compiled_go_files.iter();
    compiled.chain(&package.go_files)
}

impl<S: Source> Bounds<'_, S> {
    /// Whether `package`, which is not of files named on a command
    /// line and has no open file, is in the workspace of the view.
    fn holds(&self, package: &Package) -> bool {
        // A file counts that is not below a directory `vendor` and
        // that the filters keep.
        let mut counted = sources(package).filter_map(|uri| {
            let below_vendor = uri.as_str().contains("/vendor/");
            let path = path_of(uri.as_str()).unwrap_or_default();
            (!below_vendor && !self.filter.leaves_out(&path)).then_some(path)
        });
        // Without modules, or when the workspace is not to grow to
        // the whole module, one such file is in the folder.
        let whole = self.by_modules && self.expand;
        if !counted.any(|path| whole || in_dir(self.filter.dir(), &path)) {
            return false;
        }
        if !self.by_modules {
            return true;
        }
        let gomod = match (&package.module, package.compiled_go_files.first()) {
            (Some(module), _) => uri_from_path(&module.go_mod),
            // The `go` command names no module for the packages of
            // its own tree: the `go.mod` file nearest to the first
            // file stands in.
            (None, Some(first)) => {
                let dir = dir_path(first.as_str()).unwrap_or_default();
                let found = find_root(self.source, &uri_from_path(&dir), "go.mod");
                if found.is_empty() {
                    return false;
                }
                found
            }
            (None, None) => return false,
        };
        self.modules.contains(&gomod)
    }

    /// Whether `package` of `graph`, which is of files named on a
    /// command line, is the user's own. It belongs to no view, unless
    /// it is a program of its own that is open, and then only while
    /// some file of it has no other package.
    fn owns_arguments(&self, graph: &Graph, package: &Package) -> bool {
        let has_others = |uri: &Uri| {
            let mut of_file = graph.for_file(uri.as_str());
            of_file.any(|other| !of_arguments(other.id.as_str()))
        };
        let is_open = |uri: &Uri| self.open.contains(&uri.as_str());
        package.standalone && !sources(package).all(has_others) && sources(package).any(is_open)
    }

    /// The IDs of the packages of `graph` with an open file, in
    /// order, but for those of files named on a command line. The
    /// graph knows every other package of a file, so the open files
    /// are looked up and not the files of every package.
    fn opened<'g>(&self, graph: &'g Graph) -> Vec<&'g Id> {
        let of_open = self.open.iter().flat_map(|uri| graph.for_file(uri));
        let mut opened: Vec<&Id> = of_open.map(|package| &package.id).collect();
        opened.sort_unstable();
        opened
    }
}

/// The packages of `graph` that are the user's own in a view with
/// `bounds`, in the order of their IDs.
///
/// Each comes with the path gopls loads it by: its own, or for a
/// package made for a test the path of the package under test. A
/// package made anew for the test of another package is never one.
#[must_use]
pub fn workspace_packages<S: Source>(graph: &Graph, bounds: &Bounds<'_, S>) -> Vec<(Id, PkgPath)> {
    let mut chosen = Vec::new();
    let opened = bounds.opened(graph);
    for package in graph.packages() {
        let (path, tested) = (&package.pkg_path, &package.for_test);
        let its_test = path.as_str().strip_suffix("_test") == Some(tested.as_str());
        let by = if tested.as_str().is_empty() {
            path
        } else if tested == path || its_test {
            tested
        } else {
            continue;
        };
        let owned = if of_arguments(package.id.as_str()) {
            bounds.owns_arguments(graph, package)
        } else {
            opened.binary_search(&&package.id).is_ok() || bounds.holds(package)
        };
        if owned {
            chosen.push((package.id.clone(), by.clone()));
        }
    }
    chosen
}
