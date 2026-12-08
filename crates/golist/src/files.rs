//! The file system as the loader reads it.
//!
//! The loader asks for two things only: what a directory holds and what
//! a file holds. A test answers from memory, the server answers with the
//! text of an open file where the editor has one.

use std::io;

/// What an entry of a directory is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// Anything else, such as a link. The loader does not follow one: it
    /// answers that the `go` command is needed.
    Other,
}

/// One entry of a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its name.
    pub name: Box<str>,
    /// What it is.
    pub kind: Kind,
}

/// What a directory holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// The entries, in the order of their names.
    pub entries: Vec<Entry>,
    /// Whether a file of the directory changed in the last two seconds,
    /// or is held by the editor. The `go` command reads such a directory
    /// with `go/build`, and any other through its index, and the two do
    /// not agree on a broken package.
    pub fresh: bool,
}

/// A file system.
///
/// A path is absolute and clean. An error of the kind `NotFound` or
/// `NotADirectory` says that nothing is there. Any other error makes the
/// loader answer that the `go` command is needed.
pub trait Files {
    /// The entries of the directory `dir`.
    ///
    /// # Errors
    ///
    /// The error of reading the directory.
    fn read_dir(&self, dir: &str) -> io::Result<Folder>;

    /// The contents of the file `path`.
    ///
    /// # Errors
    ///
    /// The error of reading the file.
    fn read(&self, path: &str) -> io::Result<Vec<u8>>;
}
