//! What one source file says about itself, whatever the build is for.
//!
//! Reading a file is the costly half of finding the files of a package,
//! and its answer depends on the file alone. So it is kept apart from the
//! judging in `import.rs`: a caller can keep a [`Scanned`] for as long as
//! the file does not change, and judge it for any number of builds. Go's
//! module index is built the same way.

use super::gofile::GoFile;
use super::header::{Header, Unread, head};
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
    /// Reads the top of the file `name`, or answers `None` for a file
    /// that is no source of a package: one whose name starts with `_` or
    /// `.`, and one with an extension that no build tool reads.
    ///
    /// `read` gives the contents of the file, owned or borrowed. Its
    /// error is Go's text for a file that cannot be opened, such as
    /// `open /d/x.go: permission denied`. An object file, `.syso`, is not
    /// read.
    pub fn scan<R, B>(name: &str, read: R) -> Option<Self>
    where
        R: FnOnce() -> Result<B, Box<str>>,
        B: AsRef<[u8]>,
    {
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
            read()
                .map_err(Unread::Open)
                .and_then(|source| top(kind, source.as_ref()))
        };
        Some(Self {
            name: name.into(),
            kind,
            top,
        })
    }
}

/// Reads the top of `source`, a file of kind `kind`.
fn top(kind: Kind, source: &[u8]) -> Result<Top, Unread> {
    let head = head(kind, source)?;
    let header = Header::read(head)?;
    let go = (kind == Kind::Go).then(|| Box::new(GoFile::read(without_mark(source), head)));
    Ok(Top { header, go })
}
