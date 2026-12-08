//! A package as its directory shows it: Go's `build.Package`, as far as
//! `go list` prints it.

use std::fmt::{self, Display, Formatter};

use super::context::Context;
use super::import::{Flavour, import};
use super::list::{Declared, List, Part};
use super::scan::Scanned;

/// A place in a file, as Go's `token.Position` prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    /// The path of the file, or what a `//line` directive says it is.
    pub file: Box<str>,
    /// The line, from 1.
    pub line: u32,
    /// The column in bytes, from 1, or 0 where a `//line` directive gives
    /// none.
    pub column: u32,
}

impl Display for Position {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { file, line, column } = self;
        if !file.is_empty() {
            write!(f, "{file}:")?;
        }
        if *column == 0 {
            write!(f, "{line}")
        } else {
            write!(f, "{line}:{column}")
        }
    }
}

/// A file of a package and the list it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The list.
    pub list: List,
    /// The name of the file.
    pub name: Box<str>,
}

/// An import path or an embed pattern of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    /// Which of the two it is.
    pub declared: Declared,
    /// The part of the package that has it.
    pub part: Part,
    /// The path or the pattern.
    pub text: Box<str>,
    /// Where the files of the package have it first, in the order of
    /// their names.
    pub first: Position,
}

/// One error of the parser: an entry of Go's `scanner.ErrorList`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// Where it is.
    pub at: Position,
    /// Go's message.
    pub message: Box<str>,
}

impl Display for SyntaxError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

/// Two files of a directory that are in different packages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The directory.
    pub dir: Box<str>,
    /// The package of the first Go file, and the other one.
    pub packages: [Box<str>; 2],
    /// The file that gave the package its name, and the one that is in
    /// the other.
    pub files: [Box<str>; 2],
}

/// The first thing that is wrong with a directory as a package. It
/// prints as Go's error does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No Go file of the directory is for this build: Go's `NoGoError`.
    /// It holds the directory.
    NoGo(Box<str>),
    /// Go's `MultiplePackageError`.
    MultiplePackages(Box<Clash>),
    /// A Go file does not parse: Go's `scanner.ErrorList`, which has at
    /// least one entry.
    Syntax(Vec<SyntaxError>),
    /// Any other error, as Go words it.
    Other(Box<str>),
}

impl Display for Fault {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoGo(dir) => write!(f, "no buildable Go source files in {dir}"),
            Self::MultiplePackages(clash) => {
                let Clash {
                    dir,
                    packages: [first, other],
                    files: [first_file, other_file],
                } = &**clash;
                write!(
                    f,
                    "found packages {first} ({first_file}) and {other} ({other_file}) in {dir}"
                )
            }
            Self::Syntax(errors) => {
                let Some((first, more)) = errors.split_first() else {
                    return f.write_str("no errors");
                };
                if more.is_empty() {
                    write!(f, "{first}")
                } else {
                    write!(f, "{first} (and {} more errors)", more.len())
                }
            }
            Self::Other(text) => f.write_str(text),
        }
    }
}

/// What a directory holds as a Go package in one build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// The directory.
    pub dir: Box<str>,
    /// The package name, without the `_test` of an external test. It is
    /// empty when no Go file is for the build.
    pub name: Box<str>,
    /// Whether a Go file says `//go:binary-only-package`.
    pub binary_only: bool,
    /// The first thing that is wrong. The rest still says what could be
    /// read.
    pub fault: Option<Fault>,
    /// Every file with the list it is on, in the order of the names. A
    /// file that is invalid is also here a second time, for that list.
    pub files: Vec<Listed>,
    /// The imports and embed patterns, each once for its part of the
    /// package, sorted by kind, part and text.
    pub declarations: Vec<Declaration>,
}

impl Package {
    /// What the directory `dir` holds as a package in the build
    /// `context`: Go's `ImportDir`.
    ///
    /// `files` are the source files of the directory, each as
    /// [`Scanned::scan`] read it. Their order does not matter: they are
    /// taken in the order of their names, as Go reads a directory.
    pub fn import<'a, I>(context: &Context, flavour: Flavour, dir: &str, files: I) -> Self
    where
        I: IntoIterator<Item = &'a Scanned>,
    {
        let mut files: Vec<&Scanned> = files.into_iter().collect();
        files.sort_by_key(|file| &*file.name);
        import(context, flavour, dir, &files)
    }

    /// The names of the files on `list`, in the order of the names.
    pub fn listed(&self, list: List) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .filter(move |listed| listed.list == list)
            .map(|listed| &*listed.name)
    }

    /// The import paths, or the embed patterns, of one part of the
    /// package, sorted and each once: Go's `Imports`, `TestImports`,
    /// `XTestImports`, `EmbedPatterns` and so on.
    pub fn declared(&self, declared: Declared, part: Part) -> impl Iterator<Item = &Declaration> {
        let wanted = (declared, part);
        self.declarations
            .iter()
            .filter(move |declaration| (declaration.declared, declaration.part) == wanted)
    }
}
