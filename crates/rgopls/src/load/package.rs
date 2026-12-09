//! A package as `packages.Load` hands it to gopls, in the mode gopls
//! loads with: names, files, imports, module, errors.

/// The ID of the package that the `go` command makes of files named
/// on its command line.
pub const ARGUMENTS: &str = "command-line-arguments";

/// What `go list` said is wrong with a package: go/packages' `Error`.
/// In the mode gopls loads with every one is of the kind `ListError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Where: `file:line:col`, `file:line`, or nothing.
    pub pos: String,
    /// What.
    pub msg: String,
}

/// An error as `go list` prints it of a package or of one that a
/// package depends on: go/packages' `PackageError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The way from a package of the command line to the one that has
    /// the error.
    pub import_stack: Vec<String>,
    /// Where.
    pub pos: String,
    /// What.
    pub err: String,
}

/// The module of a package: the fields of go/packages' `Module` that
/// gopls reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// The path of the module.
    pub path: String,
    /// Its version.
    pub version: String,
    /// The module that stands in for it.
    pub replace: Option<Box<Self>>,
    /// The directory that holds its files.
    pub dir: String,
    /// The path of its `go.mod`.
    pub go_mod: String,
    /// The Go version it asks for.
    pub go_version: String,
}

/// One package: go/packages' `Package`, without its imports, which a
/// load keeps beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    /// What the `go` command calls the package, such as `a [a.test]`.
    pub id: String,
    /// The name in its package clauses.
    pub name: String,
    /// Its import path: the ID up to the first space.
    pub pkg_path: String,
    /// Its directory.
    pub dir: String,
    /// The package under test, for a package built for a test.
    pub for_test: String,
    /// Its Go files, cgo files among them, as absolute paths.
    pub go_files: Vec<String>,
    /// The Go files the compiler gets.
    pub compiled_go_files: Vec<String>,
    /// Its files of C, assembly and the like.
    pub other_files: Vec<String>,
    /// The files its `//go:embed` lines name.
    pub embed_files: Vec<String>,
    /// The files that build constraints leave out.
    pub ignored_files: Vec<String>,
    /// What `go list` said is wrong with it.
    pub errors: Vec<Problem>,
    /// The errors of packages it depends on.
    pub deps_errors: Vec<Listed>,
    /// Its module.
    pub module: Option<Module>,
}

impl Problem {
    /// The problem as an error of the whole load: Go's
    /// `packages.Error.Error`.
    #[must_use]
    pub fn text(&self) -> String {
        let pos = if self.pos.is_empty() { "-" } else { &self.pos };
        format!("{pos}: {}", self.msg)
    }
}
