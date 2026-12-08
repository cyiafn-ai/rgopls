//! Why a listing was not made here.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Why the `go` command has to answer a request.
///
/// The loader answers only where it can answer as `go list` does. For
/// anything else it names the reason, so that the caller can run the
/// `go` command instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NeedsGo {
    /// No `go.mod` is in the working directory or above it.
    NoModule,
    /// A `go.work` file is in the working directory or above it.
    Workspace,
    /// The module is inside GOROOT.
    InGoroot,
    /// The module has a `vendor` directory.
    Vendor,
    /// The `go.mod` file does not parse. It holds Go's errors.
    GoMod(Box<str>),
    /// The `go.mod` file has a directive that is not handled yet. It
    /// holds the verb.
    Directive(&'static str),
    /// The module asks for a newer Go than the toolchain.
    NewerGo,
    /// The module path is one the `go` command refuses.
    ModulePath,
    /// A pattern that is not handled yet. It holds the pattern.
    Pattern(Box<str>),
    /// An entry that is neither a file nor a directory. It holds the
    /// path.
    Irregular(Box<str>),
    /// A file or directory that cannot be read. It holds the path and
    /// the error.
    Unreadable(Box<str>),
    /// The `go.mod` file is not as the `go` command would write it, so
    /// the `go` command refuses to work with it.
    Untidy,
    /// A package has a `//go:debug` line, which the `go` command checks
    /// when it builds the package. It holds the import path.
    GoDebug(Box<str>),
    /// A package has SWIG files, which the `go` command gives to the
    /// `swig` tool when it builds the package. It holds the import
    /// path.
    Swig(Box<str>),
    /// A package without Go files is built for two tests. The `go`
    /// command reports that only for the copy it builds first, and
    /// which one that is follows from the order of its build. It holds
    /// the import path.
    TestCopies(Box<str>),
    /// The loader asked itself for a package it never made. That is a
    /// fault of the loader, which the `go` command then makes up for.
    Internal,
}

impl Display for NeedsGo {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoModule => f.write_str("no go.mod file"),
            Self::Workspace => f.write_str("a go.work file"),
            Self::InGoroot => f.write_str("a module inside GOROOT"),
            Self::Vendor => f.write_str("a vendor directory"),
            Self::GoMod(errors) => write!(f, "go.mod does not parse: {errors}"),
            Self::Directive(verb) => write!(f, "the directive {verb} in go.mod"),
            Self::NewerGo => f.write_str("go.mod asks for a newer Go"),
            Self::ModulePath => f.write_str("the module path"),
            Self::Pattern(pattern) => write!(f, "the pattern {pattern}"),
            Self::Irregular(path) => write!(f, "{path} is no file and no directory"),
            Self::Unreadable(text) => write!(f, "cannot read {text}"),
            Self::Untidy => f.write_str("go.mod needs an update"),
            Self::GoDebug(path) => write!(f, "a //go:debug line in {path}"),
            Self::Swig(path) => write!(f, "SWIG files in {path}"),
            Self::TestCopies(path) => write!(f, "two test copies of {path} without Go files"),
            Self::Internal => f.write_str("a fault of the loader"),
        }
    }
}

impl Error for NeedsGo {}

/// What a step of the loader gives: its result, or the reason why the
/// `go` command is needed.
pub type Step<T> = Result<T, NeedsGo>;
