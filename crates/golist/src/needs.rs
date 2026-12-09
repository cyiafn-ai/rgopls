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
    /// The module is inside the module cache.
    InModuleCache,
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
    /// The `go` command stops over what it finds once it has read the
    /// `go.mod` file: the file is not as it would write it, `go.sum` is
    /// malformed or does not agree with the module cache, the `go.mod`
    /// files of the required modules cannot all be read, or one of them
    /// asks for a newer Go. One reason covers them all, because the `go`
    /// command meets them in an order of its own.
    Stops,
    /// The `go.mod` file requires modules and is written for a Go older
    /// than 1.17, which reads the `go.mod` file of every module below
    /// those. That is not done yet.
    Unpruned,
    /// A requirement of the `go.mod` file that the `go` command first
    /// asks a server about: a version that is not written in full, or a
    /// module path that no server has. It holds the module path.
    Requirement(Box<str>),
    /// The module cache holds something for a module that is not as the
    /// `go` command leaves it. It holds the path of the file.
    ModuleCache(Box<str>),
    /// The `go.mod` file of a required module is one that the parser
    /// for the main module's refuses. The `go` command reads it with a
    /// parser that passes over more. It holds the module and version.
    DependencyGoMod(Box<str>),
    /// The module cache lacks a file or a directory of a module, which
    /// the `go` command would download.
    Download,
    /// `go.sum` has no line for a module or for its `go.mod` file. The
    /// `go` command gives the packages that need it an error.
    Sums,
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
    /// A package that its own test makes import itself is built for
    /// another test too. The `go` command gives the package the error
    /// of the cycle while it copies the package for the other test,
    /// both at once, so the copy has that error in some runs and the
    /// one from before in others. It holds the import path.
    TestCycle(Box<str>),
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
            Self::InModuleCache => f.write_str("a module inside the module cache"),
            Self::Vendor => f.write_str("a vendor directory"),
            Self::GoMod(errors) => write!(f, "go.mod does not parse: {errors}"),
            Self::Directive(verb) => write!(f, "the directive {verb} in go.mod"),
            Self::NewerGo => f.write_str("go.mod asks for a newer Go"),
            Self::ModulePath => f.write_str("the module path"),
            Self::Pattern(pattern) => write!(f, "the pattern {pattern}"),
            Self::Irregular(path) => write!(f, "{path} is no file and no directory"),
            Self::Unreadable(text) => write!(f, "cannot read {text}"),
            Self::Stops => f.write_str("go.mod, go.sum or the module cache stops the go command"),
            Self::Unpruned => f.write_str("requirements in a module older than go 1.17"),
            Self::Requirement(path) => write!(f, "the requirement of {path} in go.mod"),
            Self::ModuleCache(path) => write!(f, "{path} in the module cache"),
            Self::DependencyGoMod(module) => write!(f, "the go.mod file of {module}"),
            Self::Download => f.write_str("a module that is not in the module cache"),
            Self::Sums => f.write_str("a module that go.sum has no line for"),
            Self::GoDebug(path) => write!(f, "a //go:debug line in {path}"),
            Self::Swig(path) => write!(f, "SWIG files in {path}"),
            Self::TestCopies(path) => write!(f, "two test copies of {path} without Go files"),
            Self::TestCycle(path) => {
                write!(
                    f,
                    "a test copy of {path}, whose own test has an import cycle"
                )
            }
            Self::Internal => f.write_str("a fault of the loader"),
        }
    }
}

impl Error for NeedsGo {}

/// What a step of the loader gives: its result, or the reason why the
/// `go` command is needed.
pub type Step<T> = Result<T, NeedsGo>;
