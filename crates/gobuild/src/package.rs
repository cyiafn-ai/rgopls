//! A package as its directory shows it: Go's `build.Package`, as far as
//! `go list` prints it.

use std::fmt::{self, Display, Formatter};

use super::context::Context;
use super::gofile::Place;
use super::import::{Flavour, Reading, import};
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

/// A `//go:debug` line above a package clause: one of Go's
/// `Directives` that the `go` command checks when it builds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugLine {
    /// The part of the package whose file has it.
    pub part: Part,
    /// The comment, from its `//` to the end of the line.
    pub text: Box<str>,
    /// Where it is, as Go has it.
    pub position: Position,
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
    /// The first file that has it, in the order of the names, as its
    /// place in [`Package::files`].
    pub file: usize,
    /// Where it is in that file. [`Package::position`] makes Go's
    /// position of the two, which only an error needs.
    pub place: Place,
}

/// One error of the parser: an entry of Go's `scanner.ErrorList`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// Where it is.
    pub at: Position,
    /// Go's message.
    pub message: Box<str>,
}

impl SyntaxError {
    /// What Go's `scanner.ErrorList.Sort` sorts the error by. Go shows
    /// the first of the sorted errors of a file, and a `//line`
    /// directive can give a later error the earlier file name.
    #[must_use]
    pub fn sort_key(&self) -> (&str, u32, u32, &str) {
        let Position { file, line, column } = &self.at;
        (file, *line, *column, &self.message)
    }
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
    /// The path that the import comments of the package clauses name,
    /// where they were read ([`Package::import_outside_modules`]): Go's
    /// `ImportComment`.
    pub import_comment: Option<Box<[u8]>>,
    /// The `//go:debug` lines above the package clauses, in the order
    /// of the files and of each file: what the `go` command checks of
    /// Go's `Directives`, `TestDirectives` and `XTestDirectives` when
    /// it builds the part.
    pub debug_lines: Vec<DebugLine>,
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
    /// `dir` is the path of the directory, which is not empty: Go
    /// refuses an empty one before it reads anything. `files` are the
    /// source files of the directory, each as
    /// [`Scanned::scan`] read it. Their order does not matter: they are
    /// taken in the order of their names, as Go reads a directory.
    pub fn import<'a, I>(context: &Context, flavour: Flavour, dir: &str, files: I) -> Self
    where
        I: IntoIterator<Item = &'a Scanned>,
    {
        let reading = Reading {
            flavour,
            comments: false,
            all_files: false,
        };
        Self::read(context, reading, dir, files)
    }

    /// The package that the `go` command makes of Go files named on a
    /// command line: Go's `ImportDir` with `UseAllFiles` over a
    /// directory that shows these files alone. `files` are the named
    /// files of the directory `dir` in the order of the command line,
    /// which is the order of the lists and decides which file names
    /// the package. Every one counts, whatever its name and its build
    /// constraint say. `go/build` reads them, without import comments.
    #[must_use]
    pub fn import_named(context: &Context, dir: &str, files: &[&Scanned]) -> Self {
        let reading = Reading {
            flavour: Flavour::Build,
            comments: false,
            all_files: true,
        };
        import(context, reading, dir, files)
    }

    /// What the directory `dir` holds as a package for the `go` command
    /// outside modules: Go's `ImportDir` with `ImportComment`, read by
    /// `go/build`. The import comment of each package clause is read
    /// too, and a file whose comment is no path, or names another path
    /// than an earlier file, is invalid. The arguments are those of
    /// [`Self::import`], with files that
    /// [`Scanned::scan_with_comments`] read: a plain scan has no
    /// comments.
    pub fn import_outside_modules<'a, I>(context: &Context, dir: &str, files: I) -> Self
    where
        I: IntoIterator<Item = &'a Scanned>,
    {
        let reading = Reading {
            flavour: Flavour::Build,
            comments: true,
            all_files: false,
        };
        Self::read(context, reading, dir, files)
    }

    /// Sorts `files` by name and reads them as `reading` says.
    fn read<'a, I>(context: &Context, reading: Reading, dir: &str, files: I) -> Self
    where
        I: IntoIterator<Item = &'a Scanned>,
    {
        let mut files: Vec<&Scanned> = files.into_iter().collect();
        files.sort_by_key(|file| &*file.name);
        import(context, reading, dir, &files)
    }

    /// The path of the file `name` of the directory.
    pub(crate) fn path(&self, name: &str) -> String {
        gopath::join(&self.dir, name)
    }

    /// Go's position for `place` in the file `name` of the directory. A
    /// `//line` directive names a file relative to the directory.
    #[must_use]
    pub fn position_in(&self, name: &str, place: &Place) -> Position {
        let file = match place.file.as_deref() {
            None => self.path(name),
            Some("") => String::new(),
            Some(written) => {
                let cleaned = gopath::clean(written);
                if gopath::is_abs(&cleaned) {
                    cleaned
                } else {
                    self.path(&cleaned)
                }
            }
        };
        Position {
            file: file.into(),
            line: place.line,
            column: place.column,
        }
    }

    /// Where the files of the package have `declaration` first, as Go
    /// prints it.
    #[must_use]
    pub fn position(&self, declaration: &Declaration) -> Position {
        let name = self
            .files
            .get(declaration.file)
            .map_or("", |listed| &*listed.name);
        self.position_in(name, &declaration.place)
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
