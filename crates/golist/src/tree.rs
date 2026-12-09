//! The directories the loader has read, each read once.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, ErrorKind};

use gobuild::{Flavour, Scanned};
use gopath::join;

use super::files::{Entry, Files, Kind};
use super::needs::{NeedsGo, Step};
use super::paths::{base, in_dir, parent};

/// A directory that was read.
#[derive(Debug)]
pub struct Dir {
    /// Its path.
    pub path: Box<str>,
    /// Its entries, in the order of their names.
    pub entries: Vec<Entry>,
    /// Whether the `go` command would read it with `go/build`, not
    /// through its index.
    pub fresh: bool,
    /// Its source files as `gobuild` reads them, once [`Tree::scan`] has
    /// read them.
    pub scanned: Vec<Scanned>,
    /// Whether the files were read.
    pub is_scanned: bool,
}

impl Dir {
    /// The way the `go` command reads this directory where it may use
    /// its index.
    pub(crate) fn flavour(&self) -> Flavour {
        // The index leaves out the copies of the FIPS module.
        if self.fresh || self.path.contains("internal/fips140/v") {
            Flavour::Build
        } else {
            Flavour::Index
        }
    }

    /// Go's `fsys.IsGoDir`: whether a file here is named as a Go file.
    pub(crate) fn has_go_named(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.kind == Kind::File && entry.name.ends_with(".go"))
    }

    /// The index's `IsGoDir`: whether a Go file here is a source file,
    /// which one that starts with `_` or `.` is not.
    pub(crate) fn has_go_source(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry.kind == Kind::File
                && entry.name.ends_with(".go")
                && !entry.name.starts_with(['_', '.'])
        })
    }

    /// Whether Go files are here for the reader that [`Self::flavour`]
    /// names.
    pub(crate) fn has_go(&self) -> bool {
        match self.flavour() {
            Flavour::Build => self.has_go_named(),
            Flavour::Index => self.has_go_source(),
        }
    }
}

/// The place of a directory in a [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirId(usize);

/// The directories read so far.
#[derive(Debug)]
pub struct Tree<'f, F> {
    /// Where they are read from.
    files: &'f F,
    /// The place of each path asked for, or `None` for no directory.
    known: HashMap<Box<str>, Option<DirId>>,
    /// The directories.
    dirs: Vec<Dir>,
    /// The module cache. The `go` command reads a module there through
    /// an index that it keeps for good, whenever the files were written.
    module_cache: &'f str,
    /// Whether a scan reads import comments, which a listing without
    /// modules needs and no other.
    reads_comments: bool,
}

/// Whether an error says that nothing is there.
fn is_absent(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// The reason to give up for an error of reading `path`.
fn unreadable(path: &str, error: &io::Error) -> NeedsGo {
    NeedsGo::Unreadable(format!("{path}: {error}").into())
}

/// Reads the source files among the `entries` of the directory `path`,
/// with their import comments where `comments` says so.
fn scan_files<F: Files>(
    files: &F,
    path: &str,
    entries: &[Entry],
    comments: bool,
) -> Step<Vec<Scanned>> {
    if let Some(odd) = entries.iter().find(|entry| entry.kind == Kind::Other) {
        return Err(NeedsGo::Irregular(join(path, &odd.name).into()));
    }
    let failed = RefCell::new(None);
    let read = |name: &str| {
        let file = join(path, name);
        files.read(&file).map_err(|error| {
            failed.replace(Some(unreadable(&file, &error)));
            Box::<str>::default()
        })
    };
    let names = entries.iter().filter(|entry| entry.kind == Kind::File);
    let scan = |entry: &Entry| {
        if comments {
            Scanned::scan_with_comments(&entry.name, || read(&entry.name))
        } else {
            Scanned::scan(&entry.name, || read(&entry.name))
        }
    };
    let scanned = names.filter_map(scan).collect();
    failed.into_inner().map_or(Ok(scanned), Err)
}

impl<'f, F: Files> Tree<'f, F> {
    /// A tree with nothing read. `module_cache` is the directory of
    /// the module cache.
    pub(crate) fn new(files: &'f F, module_cache: &'f str) -> Self {
        Self {
            files,
            known: HashMap::new(),
            dirs: Vec::new(),
            module_cache,
            reads_comments: false,
        }
    }

    /// Makes every scan from now on read import comments. A listing
    /// without modules asks for it before it scans a directory.
    pub(crate) const fn read_comments(&mut self) {
        self.reads_comments = true;
    }

    /// The directory `path`, read now or before, or `None` where there
    /// is no such directory.
    pub(crate) fn open(&mut self, path: &str) -> Step<Option<DirId>> {
        if let Some(known) = self.known.get(path) {
            return Ok(*known);
        }
        let id = match self.files.read_dir(path) {
            Ok(folder) => {
                self.dirs.push(Dir {
                    path: path.into(),
                    entries: folder.entries,
                    fresh: folder.fresh && in_dir(path, self.module_cache).is_none(),
                    scanned: Vec::new(),
                    is_scanned: false,
                });
                Some(DirId(self.dirs.len().saturating_sub(1)))
            }
            Err(error) if is_absent(&error) => None,
            Err(error) => return Err(unreadable(path, &error)),
        };
        self.known.insert(path.into(), id);
        Ok(id)
    }

    /// A directory that was opened.
    pub(crate) fn dir(&self, id: DirId) -> Option<&Dir> {
        self.dirs.get(id.0)
    }

    /// The directory `path` with its source files read, or `None` where
    /// there is no such directory.
    pub(crate) fn scan(&mut self, path: &str) -> Step<Option<&Dir>> {
        let Some(id) = self.open(path)? else {
            return Ok(None);
        };
        let (files, comments) = (self.files, self.reads_comments);
        let Some(dir) = self.dirs.get_mut(id.0) else {
            return Ok(None);
        };
        if !dir.is_scanned {
            dir.scanned = scan_files(files, path, &dir.entries, comments)?;
            dir.is_scanned = true;
        }
        Ok(Some(dir))
    }

    /// What is at `path`: a file, a directory or nothing.
    pub(crate) fn kind(&mut self, path: &str) -> Step<Option<Kind>> {
        if path == "/" {
            return Ok(Some(Kind::Dir));
        }
        let Some(id) = self.open(parent(path))? else {
            return Ok(None);
        };
        let name = base(path);
        let entry = self
            .dir(id)
            .and_then(|dir| dir.entries.iter().find(|entry| *entry.name == *name));
        match entry.map(|entry| entry.kind) {
            Some(Kind::Other) => Err(NeedsGo::Irregular(path.into())),
            kind @ (Some(Kind::File | Kind::Dir) | None) => Ok(kind),
        }
    }

    /// Whether `path` is under a file, where Go's `stat` answers `not a
    /// directory` and not that nothing is there.
    pub(crate) fn is_under_file(&mut self, path: &str) -> Step<bool> {
        let mut at = parent(path);
        loop {
            match self.kind(at)? {
                Some(Kind::Dir | Kind::Other) => return Ok(false),
                Some(Kind::File) => return Ok(true),
                None => at = parent(at),
            }
        }
    }

    /// Whether a file, and no directory, is at `path`.
    pub(crate) fn is_file(&mut self, path: &str) -> Step<bool> {
        Ok(self.kind(path)? == Some(Kind::File))
    }

    /// Whether a directory is at `path`.
    pub(crate) fn is_dir(&mut self, path: &str) -> Step<bool> {
        Ok(self.kind(path)? == Some(Kind::Dir))
    }

    /// The contents of the file `path`.
    pub(crate) fn read(&self, path: &str) -> Step<Vec<u8>> {
        self.files
            .read(path)
            .map_err(|error| unreadable(path, &error))
    }
}
