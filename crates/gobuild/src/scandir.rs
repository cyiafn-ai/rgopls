//! What the files of a directory import: Go's `ScanDir`.
//!
//! Before the `go` command reads a package, its module loader finds out
//! which modules the package needs, and for that it reads the imports of
//! every directory with rules of its own. Which packages it found there
//! decides later which imports of a package resolve, so a loader that is
//! to agree with `go list` has to see what that reader saw.
//!
//! There are two of them, as for the package itself: `imports.ScanDir`
//! for a directory with a file that changed in the last two seconds, and
//! the module index for any other. [`Flavour`] says which to follow.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::context::{Context, name_is_for};
use super::gofile::GoFile;
use super::header::Unread;
use super::import::Flavour;
use super::list::Kind;
use super::scan::{Scanned, Top};

/// The import paths of a directory, sorted, each once. A path is what a
/// file has between the quotes: it may be no import path, and from
/// `imports.ScanDir` it may be no UTF-8.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirImports<'a> {
    /// What the files of the package import.
    pub imports: Vec<&'a [u8]>,
    /// What the test files import.
    pub test_imports: Vec<&'a [u8]>,
}

/// Why the imports of a directory cannot be found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanFault {
    /// No Go file of the directory is for the build.
    NoGo,
    /// A file cannot be read. The text is Go's.
    Unread(Box<str>),
}

impl Display for ScanFault {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoGo => "no Go source files",
            Self::Unread(text) => text,
        })
    }
}

impl Error for ScanFault {}

/// The imports of one file, or `None` for a file that is left out.
type Listed<I> = Result<Option<I>, ScanFault>;

/// Whether the constraint at the top of a file holds for the module
/// loader. A wrong `//go:build` line does not.
fn loader_takes(context: &Context, top: &Top) -> bool {
    let Ok(constraint) = &top.header.constraint else {
        return false;
    };
    let holds = |x: &buildconstraint::Expr| x.eval(|tag| context.loader_tag(tag));
    constraint.as_ref().is_none_or(holds)
}

/// What `imports.ScanDir` makes of the file `file` of `dir`.
fn read_imports<'a>(
    context: &Context,
    dir: &str,
    file: &'a Scanned,
) -> Listed<impl Iterator<Item = &'a [u8]> + use<'a>> {
    let nul = || {
        let path = gopath::join(dir, &file.name);
        ScanFault::Unread(format!("reading {path}: unexpected NUL in input").into())
    };
    let top = match &file.top {
        Ok(top) => top,
        Err(Unread::Open(text)) => return Err(ScanFault::Unread(text.clone())),
        Err(Unread::Nul | Unread::MultipleGoBuild { nul_follows: true }) => return Err(nul()),
        // What is no regular file is not looked at, and a file with two
        // `//go:build` lines is for no build.
        Err(
            Unread::Irregular(_) | Unread::MultipleGoBuild { nul_follows: false } | Unread::Syntax,
        ) => return Ok(None),
    };
    let go = top.go.as_deref();
    if go.is_some_and(GoFile::loader_refuses) {
        return Err(nul());
    }
    let imports_c = go.is_some_and(GoFile::loader_sees_c);
    let left_out = (imports_c && !context.loader_tag("cgo")) || !loader_takes(context, top);
    let paths = go.into_iter().flat_map(GoFile::loader_paths);
    Ok((!left_out).then_some(paths))
}

/// What the module index makes of the file `file`: a file that cannot be
/// read counts, and imports nothing.
fn indexed_imports<'a>(
    context: &Context,
    file: &'a Scanned,
) -> Option<impl Iterator<Item = &'a [u8]> + use<'a>> {
    let top = file.top.as_ref().ok();
    let go = top.and_then(|top| top.go.as_deref());
    let imports_c = go.is_some_and(GoFile::imports_c);
    let left_out = (imports_c && !context.loader_tag("cgo"))
        || top.is_some_and(|top| !loader_takes(context, top));
    let imports = go.into_iter().flat_map(|go| &go.imports);
    (!left_out).then_some(imports.map(|import| import.text.as_bytes()))
}

impl<'a> DirImports<'a> {
    /// What the Go files of the directory `dir` import in the build of
    /// `context`, as the module loader of the `go` command sees it: Go's
    /// `ScanDir`. `scanned` is the files of the directory in the order of
    /// their names.
    ///
    /// # Errors
    ///
    /// When no Go file is for the build, and with [`Flavour::Build`] when
    /// a file whose name is for the build cannot be opened or has a NUL
    /// byte where the reader gets to it.
    pub fn scan(
        context: &Context,
        flavour: Flavour,
        dir: &str,
        scanned: &'a [Scanned],
    ) -> Result<Self, ScanFault> {
        let mut found = Self::default();
        let mut files = 0_usize;
        for file in scanned {
            if file.kind != Kind::Go || !name_is_for(&file.name, |tag| context.loader_tag(tag)) {
                continue;
            }
            let list = if file.name.ends_with("_test.go") {
                &mut found.test_imports
            } else {
                &mut found.imports
            };
            let taken = match flavour {
                Flavour::Build => read_imports(context, dir, file)?.map(|paths| list.extend(paths)),
                Flavour::Index => indexed_imports(context, file).map(|paths| list.extend(paths)),
            };
            files += usize::from(taken.is_some());
        }
        if files == 0 {
            return Err(ScanFault::NoGo);
        }
        for list in [&mut found.imports, &mut found.test_imports] {
            list.sort_unstable();
            list.dedup();
        }
        Ok(found)
    }
}
