//! A package as `go list` reports it.

use gobuild::{List, Listed};

/// An error of a package: Go's `PackageError`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageError {
    /// The import paths from a package of the command line to the one
    /// with the error.
    pub import_stack: Vec<Box<str>>,
    /// Where the error is, or nothing.
    pub pos: Box<str>,
    /// The error, in Go's words.
    pub err: Box<str>,
    /// Whether Go takes the error for an import cycle.
    pub is_cycle: bool,
}

/// The place of an error in [`crate::Listing::errors`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ErrorId(pub(crate) usize);

/// The place of a package among the packages that were loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PackageId(pub usize);

/// An import path that stands for a package of another path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mapped {
    /// The path as a file has it.
    pub written: Box<str>,
    /// The path of the package.
    pub resolved: Box<str>,
}

/// What `go list -compiled` reports as the files given to the compiler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compiled {
    /// Nothing: the package or one it imports has an error, or it is a
    /// package the compiler knows by itself.
    #[default]
    Nothing,
    /// The Go files of the package.
    GoFiles,
    /// The Go files and the files the `cgo` tool makes of the files that
    /// import `C`. Those are made by the `go` command.
    Cgo,
}

/// One package of a listing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    /// The directory, or nothing for a package that was not found.
    pub dir: Box<str>,
    /// The import path.
    pub import_path: Box<str>,
    /// The package name.
    pub name: Box<str>,
    /// Whether the package is in the main module, which is the module
    /// `go list` then reports for it.
    pub in_main_module: bool,
    /// Whether the package is listed only because another one needs it.
    pub dep_only: bool,
    /// The files, each with the list it is on, in the order of the
    /// names.
    pub files: Vec<Listed>,
    /// What is compiled.
    pub compiled: Compiled,
    /// The files that the `//go:embed` patterns match, sorted.
    pub embed_files: Vec<Box<str>>,
    /// The packages it imports, as `go list` prints them.
    pub imports: Vec<Box<str>>,
    /// The import paths that stand for a package of another path,
    /// sorted.
    pub import_map: Vec<Mapped>,
    /// The error of the package itself.
    pub error: Option<ErrorId>,
    /// The errors of the packages it needs.
    pub deps_errors: Vec<ErrorId>,
    /// What its tests import.
    pub test_imports: Vec<Box<str>>,
    /// What its external tests import.
    pub xtest_imports: Vec<Box<str>>,
}

/// What the build of `go list -compiled` makes of a package that has
/// no error.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Build {
    /// It lists the files that are compiled.
    #[default]
    Lists,
    /// It stops at once: a file says `//go:binary-only-package`.
    BinaryOnly,
    /// It checks the `//go:debug` lines, which is not done here.
    ChecksGoDebug,
}

/// A package while it is loaded: what is listed of it, and what only
/// the loader needs to know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loading {
    /// What is listed.
    pub public: Package,
    /// Whether the package is part of the standard library.
    pub standard: bool,
    /// Whether the import path names a directory.
    pub local: bool,
    /// What the `go` command makes of the package when it builds it,
    /// before it compiles anything.
    pub build: Build,
    /// The imports as the files have them.
    pub raw_imports: Vec<Box<str>>,
    /// The imports that the compiler needs and no file has.
    pub compiled_imports: Vec<Box<str>>,
    /// The packages of the imports, once they are all loaded. Go takes
    /// a package that is asked for before that for an import cycle.
    pub deps: Option<Vec<PackageId>>,
}

impl Package {
    /// The names of the files on `list`.
    pub fn listed(&self, list: List) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .filter(move |listed| listed.list == list)
            .map(|listed| &*listed.name)
    }

    /// Whether a file imports `C`.
    #[must_use]
    pub fn uses_cgo(&self) -> bool {
        self.listed(List::Cgo).next().is_some()
    }

    /// Whether the package has SWIG files.
    #[must_use]
    pub fn uses_swig(&self) -> bool {
        self.listed(List::Swig).next().is_some() || self.listed(List::SwigCxx).next().is_some()
    }
}
