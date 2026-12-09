//! What one source file says about itself, whatever the build is for.
//!
//! Reading a file is the costly half of finding the files of a package,
//! and its answer depends on the file alone. So it is kept apart from the
//! judging in `import.rs`: a caller can keep a [`Scanned`] for as long as
//! the file does not change, and judge it for any number of builds. Go's
//! module index is built the same way.

use super::gofile::GoFile;
use super::header::{Header, Unread, comments, go_header};
use super::list::Kind;
use super::read::without_mark;

/// The top of a source file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Top {
    /// Its build constraints.
    pub header: Header,
    /// For a Go file, its package and what it imports and embeds.
    pub go: Option<Box<GoFile>>,
}

/// A source file of a directory: its name and what its top says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    /// The name of the file in its directory.
    pub name: Box<str>,
    /// What kind of source it is.
    pub kind: Kind,
    /// What its top says, or why that cannot be read.
    pub top: Result<Top, Unread>,
}

impl Scanned {
    /// The file `name` with the top that `read` gives, or `None` for a
    /// file that is no source of a package: one whose name starts with
    /// `_` or `.`, and one with an extension that no build tool reads.
    /// An object file, `.syso`, is not read.
    fn of(name: &str, read: impl FnOnce(Kind) -> Result<Top, Unread>) -> Option<Self> {
        if name.starts_with(['_', '.']) {
            return None;
        }
        let kind = Kind::of(name)?;
        let top = if kind == Kind::Syso {
            Ok(Top {
                header: Header {
                    constraint: Ok(None),
                    binary_only: false,
                },
                go: None,
            })
        } else {
            read(kind)
        };
        Some(Self {
            name: name.into(),
            kind,
            top,
        })
    }

    /// Reads the top of the file `name`, or answers `None` for a file
    /// that is no source of a package.
    ///
    /// `read` gives the contents of the file, owned or borrowed. Its
    /// error is Go's text for a file that cannot be opened, such as
    /// `open /d/x.go: permission denied`.
    pub fn scan<R, B>(name: &str, read: R) -> Option<Self>
    where
        R: FnOnce() -> Result<B, Box<str>>,
        B: AsRef<[u8]>,
    {
        Self::read(name, read, false)
    }

    /// Reads as [`Self::scan`] does, and the import comment of the
    /// package clause of a Go file too, which only
    /// [`Package::import_outside_modules`](crate::Package::import_outside_modules)
    /// asks for. Looking for it costs a second pass over the comments
    /// above the clause, so a scan for the other readers leaves it out.
    pub fn scan_with_comments<R, B>(name: &str, read: R) -> Option<Self>
    where
        R: FnOnce() -> Result<B, Box<str>>,
        B: AsRef<[u8]>,
    {
        Self::read(name, read, true)
    }

    /// Reads the top of the file `name` through `read`, with the import
    /// comment of a Go file where `import_comment` says so.
    fn read<R, B>(name: &str, read: R, import_comment: bool) -> Option<Self>
    where
        R: FnOnce() -> Result<B, Box<str>>,
        B: AsRef<[u8]>,
    {
        Self::of(name, |kind| {
            let source = read().map_err(Unread::Open)?;
            top(kind, source.as_ref(), import_comment)
        })
    }

    /// The entry `name` of a directory that is no regular file and no
    /// directory, such as a link to nothing. `text` is Go's error for
    /// opening it. It answers `None` as [`Self::scan`] does.
    ///
    /// Go's readers do not agree on such an entry, so it has to be told
    /// from a file that cannot be opened: `go/build` and the module index
    /// try to open it, and `imports.ScanDir` passes it over.
    #[must_use]
    pub fn irregular(name: &str, text: Box<str>) -> Option<Self> {
        Self::of(name, |_| Err(Unread::Irregular(text)))
    }
}

/// Reads the top of `source`, a file of kind `kind`, with the import
/// comment of a Go file where `import_comment` says so.
fn top(kind: Kind, source: &[u8], import_comment: bool) -> Result<Top, Unread> {
    if kind != Kind::Go {
        let header = Header::read(comments(source)?)?;
        return Ok(Top { header, go: None });
    }
    let head = go_header(source)?;
    let header = Header::read(head.text).map_err(|unread| match unread {
        Unread::MultipleGoBuild { .. } => Unread::MultipleGoBuild {
            nul_follows: head.nul_follows,
        },
        other @ (Unread::Open(_) | Unread::Irregular(_) | Unread::Nul | Unread::Syntax) => other,
    })?;
    let go = Box::new(GoFile::read(without_mark(source), &head, import_comment));
    Ok(Top {
        header,
        go: Some(go),
    })
}
