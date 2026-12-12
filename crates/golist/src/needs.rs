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
    /// No `go.mod` is in the working directory or above it, or the one
    /// that is there is in `/tmp`, where the `go` command passes over
    /// it.
    NoModule,
    /// A listing without modules has a directory in GOROOT or in
    /// GOPATH whose package keeps the name of the directory: one that
    /// an import names by its directory, a `src` directory itself, a
    /// directory below a `testdata` directory of GOROOT, one that a
    /// directory of the same import path in GOROOT or in an earlier
    /// entry of GOPATH comes before, or the directory of Go files of
    /// the command line. The `go` command reads some of these another
    /// way, and stops over what others import.
    InGopath,
    /// A listing without modules has a package that is nowhere, and
    /// two importers of it with other `vendor` directories above
    /// them. The error of the `go` command names the `vendor`
    /// directories above the importer that asked first, and which that
    /// is follows from its read-ahead.
    Lost,
    /// A listing without modules has an import path that starts with
    /// `vendor`, and both GOROOT and GOPATH have a directory for it.
    /// The `go` command takes the one of GOPATH for an importer outside
    /// GOROOT, and keeps one answer for all importers, the one for the
    /// importer it reads first.
    VendorTwice,
    /// A listing without modules has a directory with an import
    /// comment that is imported by two paths, and the comment allows
    /// one of them. The `go` command reports the directory for the
    /// path it reads first, and which that is follows from its
    /// read-ahead.
    ImportComment,
    /// A listing without modules has a package with imports and an
    /// error that ends its loading before them. The `go` command reads
    /// those imports ahead or not, by a race, and what it reads first
    /// decides the error of an import comment.
    ReadAhead,
    /// A listing without modules has an import cycle through a package
    /// that is imported by a path that is not clean. The `go` command
    /// gives the package the error of the path in place of the one of
    /// the cycle, and its build then follows the cycle until it has no
    /// stack left.
    EndlessBuild,
    /// GOPATH has an entry that the `go` command refuses or warns
    /// about: one that is no absolute path, or GOROOT. It holds the
    /// entry.
    GopathEntry(Box<str>),
    /// The `go` command stops over the `go.work` file or over the
    /// `go.mod` file of a module that it names: a file that is not
    /// there or does not parse, a module twice, a module for a newer
    /// Go than the workspace is for, a `godebug` line of `go.work` that
    /// the toolchain refuses.
    WorkStops,
    /// The `go.work` file has a directive that is not handled yet, or
    /// a `godebug` line for a toolchain whose settings are not known
    /// here. It holds the verb.
    WorkDirective(&'static str),
    /// The `go.work` file names no module.
    WorkWithoutModules,
    /// The module is inside GOROOT.
    InGoroot,
    /// The module is inside the module cache.
    InModuleCache,
    /// The `go` command builds from the `vendor` directory, of a
    /// workspace or of a module older than Go 1.17.
    Vendor,
    /// The `go` command passes over two packages of the `vendor`
    /// directory that `vendor/modules.txt` does not list. It looks for
    /// packages in parallel, so the order of its warnings is a race.
    UnlistedTwice,
    /// The `go.mod` file does not parse. It holds Go's errors.
    GoMod(Box<str>),
    /// The `go.mod` file has a directive that is not handled yet, or
    /// a `godebug` line for a toolchain whose settings are not known
    /// here. It holds the verb.
    Directive(&'static str),
    /// The module asks for a newer Go than the toolchain.
    NewerGo,
    /// The module path is one the `go` command refuses.
    ModulePath,
    /// A pattern that is not handled yet. It holds the pattern.
    Pattern(Box<str>),
    /// The command line names Go files, and the `go` command stops over
    /// them: one that is not there or is a directory, files of two
    /// directories, a NUL byte, or no file left for the build once the
    /// ones that import `C` are gone without cgo.
    FilesStop,
    /// An entry that is neither a file nor a directory. It holds the
    /// path.
    Irregular(Box<str>),
    /// A file or directory that cannot be read. It holds the path and
    /// the error.
    Unreadable(Box<str>),
    /// The `go` command stops over what it finds once it has read the
    /// `go.mod` file: the file is not as it would write it, `go.sum` is
    /// malformed or does not agree with the module cache, the `go.mod`
    /// files of the required modules cannot all be read, one of them
    /// asks for a newer Go, or the toolchain refuses a `godebug` line
    /// of the file. One reason covers them all, because the `go`
    /// command meets them in an order of its own.
    Stops,
    /// A requirement of the `go.mod` file that the `go` command first
    /// asks a server about: a version that is not written in full, or a
    /// module path that no server has. It holds the module path.
    Requirement(Box<str>),
    /// A `replace` line of a main module names a directory that has no
    /// `go.mod` file, or one that does not read as the file of a
    /// module that is no main module. The `go` command gives the
    /// packages that need the module an error. It holds the directory.
    Replacement(Box<str>),
    /// The module cache holds something for a module that is not as the
    /// `go` command leaves it. It holds the path of the file.
    ModuleCache(Box<str>),
    /// The `go.mod` file of a required module does not read as the
    /// file of a module that is no main module, or declares another
    /// module. The `go` command gives the packages that need the
    /// module an error, or stops. It holds the module and version.
    DependencyGoMod(Box<str>),
    /// The module cache lacks a file or a directory of a module, which
    /// the `go` command would download.
    Download,
    /// `go.sum` has no line for a module or for its `go.mod` file. The
    /// `go` command gives the packages that need it an error. In a
    /// workspace no file has a line for it, and the `go` command asks
    /// the checksum database and writes `go.work.sum`.
    Sums,
    /// A package has a `//go:debug` line, which the `go` command checks
    /// when it builds the package, and the toolchain is one whose
    /// settings are not known here. It holds the import path.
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
            Self::InGopath => {
                f.write_str("a directory in GOPATH or GOROOT that keeps the name of a directory")
            }
            Self::Lost => f.write_str(
                "a package that is nowhere for importers with other vendor directories above",
            ),
            Self::VendorTwice => {
                f.write_str("a path under vendor that GOROOT and GOPATH both have")
            }
            Self::ImportComment => {
                f.write_str("an import comment that one of two paths to its package meets")
            }
            Self::ReadAhead => {
                f.write_str("imports that the go command reads ahead or not, behind an error")
            }
            Self::EndlessBuild => {
                f.write_str("an import cycle that the build of the go command never leaves")
            }
            Self::GopathEntry(entry) => write!(f, "the GOPATH entry {entry}"),
            Self::WorkStops => {
                f.write_str("go.work or a go.mod file it names stops the go command")
            }
            Self::WorkDirective(verb) => write!(f, "the directive {verb} in go.work"),
            Self::WorkWithoutModules => f.write_str("a go.work file that names no module"),
            Self::InGoroot => f.write_str("a module inside GOROOT"),
            Self::InModuleCache => f.write_str("a module inside the module cache"),
            Self::Vendor => f.write_str("a vendor directory"),
            Self::UnlistedTwice => {
                f.write_str("two packages of the vendor directory that modules.txt does not list")
            }
            Self::GoMod(errors) => write!(f, "go.mod does not parse: {errors}"),
            Self::Directive(verb) => write!(f, "the directive {verb} in go.mod"),
            Self::NewerGo => f.write_str("go.mod asks for a newer Go"),
            Self::ModulePath => f.write_str("the module path"),
            Self::Pattern(pattern) => write!(f, "the pattern {pattern}"),
            Self::FilesStop => f.write_str("Go files on the command line stop the go command"),
            Self::Irregular(path) => write!(f, "{path} is no file and no directory"),
            Self::Unreadable(text) => write!(f, "cannot read {text}"),
            Self::Stops => f.write_str("go.mod, go.sum or the module cache stops the go command"),
            Self::Requirement(path) => write!(f, "the requirement of {path} in go.mod"),
            Self::Replacement(dir) => write!(f, "the replacement directory {dir}"),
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
