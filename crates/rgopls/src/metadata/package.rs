//! A package of the graph: gopls's `metadata.Package`, what a
//! snapshot keeps of a package that the `go` command listed.

use std::sync::Arc;

use gotypes::Sizes;

use super::names::{Id, ImportPath, PkgPath, Uri};
use crate::load::{ARGUMENTS, Listed, Module, Problem};

/// One import of a package: a path in an import declaration with
/// the package behind it, or with none where that is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The path as the sources have it.
    pub path: ImportPath,
    /// The ID of the package.
    pub to: Option<Id>,
}

/// One package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// Its ID.
    pub id: Id,
    /// Its path.
    pub pkg_path: PkgPath,
    /// The name in its package clauses.
    pub name: String,
    /// Its Go files, cgo files among them.
    pub go_files: Vec<Uri>,
    /// The Go files the compiler gets.
    pub compiled_go_files: Vec<Uri>,
    /// The files that build constraints leave out.
    pub ignored_files: Vec<Uri>,
    /// Its files of C, assembly and the like.
    pub other_files: Vec<Uri>,
    /// Those of them that are assembly: the names that end in `.s`.
    pub asm_files: Vec<Uri>,
    /// The package under test, for a package built for a test.
    pub for_test: PkgPath,
    /// The sizes of types for its compiler and processor.
    pub sizes: Sizes,
    /// What `go list` said is wrong with it. A package that was in a
    /// ring of imports has an error.
    pub errors: Vec<Problem>,
    /// The imports of its sources, in the order of their paths.
    pub deps_by_imp_path: Vec<Import>,
    /// The packages it imports by their package paths, in the order
    /// of the paths.
    pub deps_by_pkg_path: Vec<(PkgPath, Id)>,
    /// Its module, which the standard library has none of.
    pub module: Option<Arc<Module>>,
    /// The errors of packages it depends on.
    pub deps_errors: Vec<Listed>,
    /// The directory the `go` command ran in.
    pub load_dir: Arc<str>,
    /// Whether it was made for a file that is a program of its own.
    pub standalone: bool,
}

/// Whether `id` is of a package of files named on a command line:
/// gopls's `IsCommandLineArguments`, which asks for the words
/// anywhere in the ID.
#[must_use]
pub fn of_arguments(id: &str) -> bool {
    id.contains(ARGUMENTS)
}
