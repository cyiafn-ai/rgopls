//! What a completion needs of the server about other files, and what
//! it asks for when the server has not given it yet.

use std::sync::Arc;

use super::Kind;
use crate::golang::File;

/// What an answer needs that the sources do not hold yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// What packages the file does not import are offered from: goimports
    /// reads the Go environment first.
    Unimported,
    /// The members of the packages of this name that the file does not
    /// import.
    Members(String),
}

/// What a completion needs of the server about other files.
#[derive(Debug, Default)]
pub struct Sources {
    /// The file that stands for Go's `builtin.go`, if the view has it.
    pub builtin: Option<Arc<File>>,
    /// The package paths of the packages that the package of the file
    /// imports: gopls's `DepsByPkgPath`.
    pub deps: Vec<String>,
    /// What the packages the file does not import are offered from,
    /// once goimports has read the Go environment.
    pub unimported: Option<Unimported>,
    /// The members of the packages of one name that the file does not
    /// import, once asked for.
    pub members: Option<Members>,
}

/// A package of the view that the file may import: the package path,
/// the name and how relevant goimports finds it (`ScoreImportPaths`),
/// where that is known.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    /// The package path.
    pub path: String,
    /// The name.
    pub name: String,
    /// goimports' relevance.
    pub relevance: Option<f64>,
}

/// What packages the file does not import are offered from.
///
/// They are the packages of the view that are no test variants and no
/// commands (gopls's `AllMetadata`), the standard library, and what
/// goimports scans besides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unimported {
    /// The packages of the view.
    pub known: Vec<Known>,
    /// Why goimports' scan of the directories of modules may find a
    /// package that is not built here, if it may.
    pub beyond: Option<&'static str>,
    /// `GOROOT`.
    pub goroot: String,
    /// The path of the file.
    pub file: String,
}

/// The members of the packages of one name that the file does not
/// import, where gopls's `unimported` looks for them, in its order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Members {
    /// The name.
    pub name: String,
    /// The path of the file completed in.
    pub file: String,
    /// The packages of the view of that name that the package of the
    /// file imports.
    pub ours: Vec<Offered>,
    /// The other packages of the view of that name.
    pub others: Vec<Offered>,
    /// For each import of a file of the package that gives it the name,
    /// the packages of the view of its path: gopls's `explicitPkgName`.
    pub explicit: Vec<Vec<Offered>>,
    /// Whether the module cache holds modules, whose index gopls looks
    /// in last.
    pub cached: bool,
}

/// A package of the view whose members may be offered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    /// The package path.
    pub path: String,
    /// The path of its first file.
    pub file: String,
    /// The exported members of its files, in the order of the files
    /// and of their text.
    pub members: Vec<Member>,
}

/// An exported member of a package of the view, from the syntax of its
/// file: a symbol of gopls's `symbols.Package`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The name.
    pub name: String,
    /// The kind of the item it gets.
    pub kind: Kind,
    /// For a function, the parameters as its call snippet names them:
    /// gopls's `funcParams`; empty for any other member.
    pub params: Vec<String>,
    /// For a function, its parameters and results as text: gopls's
    /// `funcSignature`.
    pub signature: String,
}
