//! The packages of a snapshot: gopls's `metadata.Graph`, which never
//! changes. A graph with other packages is a new graph.

use std::sync::Arc;

use super::cycles::break_rings;
use super::index::{Index, Pairs};
use super::names::{Id, PkgPath, Uri};
use super::package::{Package, of_arguments};

/// The packages, and where to find them.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    /// The packages in the order of their IDs.
    packages: Vec<Arc<Package>>,
    /// For the ID of a package, also of one the graph does not have,
    /// the packages that import it, in the order of their IDs.
    imported_by: Index<Id>,
    /// The packages of a package path: those that are not for a test
    /// first, then those with fewer files for the compiler, then in
    /// the order of the IDs.
    for_path: Index<PkgPath>,
    /// The packages of a file, in the order of the IDs: those that
    /// are not of files named on a command line, or without any such,
    /// the first of those that are.
    for_file: Index<Uri>,
}

/// The files that make a package one of a file: its Go files, those
/// the compiler gets and its assembly.
fn files(package: &Package) -> impl Iterator<Item = &Uri> {
    // The compiler gets the Go files of most packages.
    let same = package.compiled_go_files == package.go_files;
    let go = package.go_files.iter().filter(move |_| !same);
    package
        .compiled_go_files
        .iter()
        .chain(go)
        .chain(&package.asm_files)
}

/// The packages that import each ID among `packages`.
fn by_import(packages: &[Arc<Package>]) -> Index<Id> {
    let imports = packages
        .iter()
        .map(|package| package.deps_by_pkg_path.len())
        .sum();
    let mut imported_by = Pairs::new(packages.len(), imports);
    for (at, package) in packages.iter().enumerate() {
        for (_, id) in &package.deps_by_pkg_path {
            imported_by.add(id, at);
        }
    }
    imported_by.index()
}

/// The packages of each package path among `packages`, which are in
/// the order of their IDs: those that are not for a test first, then
/// those with fewer files for the compiler, then by ID.
fn by_path(packages: &[Arc<Package>]) -> Index<PkgPath> {
    let mut ranked: Vec<_> = packages.iter().enumerate().collect();
    ranked.sort_by_key(|(at, package)| {
        (
            !package.for_test.as_str().is_empty(),
            package.compiled_go_files.len(),
            *at,
        )
    });
    let mut for_path = Pairs::new(packages.len(), packages.len());
    for (at, package) in ranked {
        for_path.add(&package.pkg_path, at);
    }
    for_path.index()
}

/// The packages of each file among `packages`, which are in the order
/// of their IDs. A package of files named on a command line counts
/// for a file that no other package has, and only the first of them.
fn by_file(packages: &[Arc<Package>]) -> Index<Uri> {
    let count = packages
        .iter()
        .map(|package| package.compiled_go_files.len())
        .sum();
    let mut for_file = Pairs::new(count, count);
    let (named, real): (Vec<_>, Vec<_>) = packages
        .iter()
        .enumerate()
        .partition(|(_, package)| of_arguments(package.id.as_str()));
    for (at, package) in real {
        for uri in files(package) {
            for_file.add(uri, at);
        }
    }
    for (at, package) in named {
        // A file the package has twice is there after the first.
        let free: Vec<&Uri> = files(package).filter(|uri| !for_file.has(uri)).collect();
        for uri in free {
            for_file.add(uri, at);
        }
    }
    for_file.index()
}

impl Graph {
    /// The graph of `packages`, which are in the order of their IDs.
    fn of(packages: Vec<Arc<Package>>) -> Self {
        Self {
            imported_by: by_import(&packages),
            for_path: by_path(&packages),
            for_file: by_file(&packages),
            packages,
        }
    }

    /// The packages, in the order of their IDs.
    #[must_use]
    pub fn packages(&self) -> &[Arc<Package>] {
        &self.packages
    }

    /// The package with the ID `id`.
    #[must_use]
    pub fn package(&self, id: &str) -> Option<&Arc<Package>> {
        let at = self
            .packages
            .binary_search_by(|package| package.id.as_str().cmp(id));
        self.packages.get(at.ok()?)
    }

    /// The packages at `places`.
    fn at<'a>(&'a self, places: &'a [u32]) -> impl Iterator<Item = &'a Arc<Package>> {
        let places = places.iter().filter_map(|&at| usize::try_from(at).ok());
        places.filter_map(|at| self.packages.get(at))
    }

    /// The packages that import the one with the ID `id`, in the
    /// order of their IDs.
    pub fn imported_by(&self, id: &str) -> impl Iterator<Item = &Arc<Package>> {
        self.at(self.imported_by.get(id))
    }

    /// The packages with the package path `path`: a package and those
    /// made of it for tests.
    pub fn for_package_path(&self, path: &str) -> impl Iterator<Item = &Arc<Package>> {
        self.at(self.for_path.get(path))
    }

    /// The packages of the file `uri`.
    pub fn for_file(&self, uri: &str) -> impl Iterator<Item = &Arc<Package>> {
        self.at(self.for_file.get(uri))
    }

    /// The files that have a package, in no order.
    pub fn files(&self) -> impl Iterator<Item = &Uri> {
        self.for_file.names()
    }

    /// The graph without the packages whose IDs `gone` says.
    #[must_use]
    pub fn without<Gone: Fn(&Id) -> bool>(&self, gone: Gone) -> Self {
        let kept = self.packages.iter().filter(|package| !gone(&package.id));
        Self::of(kept.cloned().collect())
    }

    /// The graph with the packages `come` as well, each in place of
    /// the one with its ID, if there is one. `come` is in the order
    /// of the IDs. Imports that close a ring are taken from the
    /// packages that come.
    #[must_use]
    pub fn with(&self, mut come: Vec<Package>) -> Self {
        let stays = |package: &&Arc<Package>| {
            let found = come.binary_search_by(|new| new.id.cmp(&package.id));
            found.is_err()
        };
        let kept: Vec<Arc<Package>> = self.packages.iter().filter(stays).cloned().collect();
        break_rings(&kept, &mut come);
        let mut packages = kept;
        packages.extend(come.into_iter().map(Arc::new));
        packages.sort_by(|a, b| a.id.cmp(&b.id));
        Self::of(packages)
    }
}
