//! The files of a session: the text of each file the editor has open,
//! and which view gopls found for which file. gopls's `cache.Session`
//! with its `overlayFS` and its `viewMap`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use protocol::{MapError, Mapper, Range};

use super::head::{Head, Marks};
use super::overlay::{Action, Modification, Overlay, Splice};
use super::parses::Parses;
use crate::golang;
use crate::kind::Kind;
use crate::oserror::path_error;
use crate::typecheck::{Stamp, Texts};
use crate::views::Source;

/// The URI of an open file as the editor wrote it, and with its path
/// cleaned.
pub type Placed = (Box<str>, Box<str>);

/// The files of a session.
#[derive(Debug, Default)]
pub struct Session {
    /// The open files by their URIs, each as the editor wrote it: the
    /// same file under two names is two files.
    overlays: BTreeMap<Box<str>, Overlay>,
    /// The URIs gopls has looked for a view of, each with the number
    /// of the view it found, which it remembers also when it found
    /// none: its `viewMap`.
    sought: HashMap<Box<str>, Option<u32>>,
    /// How many changes to the texts of files there were so far.
    editions: u64,
    /// The files that were saved, closed or changed on disk, each
    /// with the number of the last such change: what was read of the
    /// file on disk before does not hold any more.
    on_disk: HashMap<Box<str>, u64>,
    /// The Go files parsed so far whose texts still stand.
    parses: Mutex<Parses>,
}

/// Whether the last element of the path of `uri` is one of `names`.
pub fn is_named(uri: &str, names: &[&str]) -> bool {
    // The decoder has read the URI as that of a file.
    let path = protocol::path_of(uri).unwrap_or_default();
    names.contains(&protocol::base(&path))
}

/// Whether `uri` names a file that decides what the views of a
/// workspace are: gopls's `isGoMod` and `isGoWork`.
pub fn is_module_file(uri: &str) -> bool {
    is_named(uri, &["go.mod", "go.work"])
}

/// The bytes of the file at `path` on disk, or Go's error for the step
/// that failed: Go's `os.ReadFile`.
///
/// # Errors
///
/// Returns the error in Go's words when the file cannot be opened or
/// read.
pub fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| {
        // A directory can be opened and then not be read. Nothing else
        // that fails after the file is open is told apart here.
        let is_dir = error.kind() == ErrorKind::IsADirectory;
        let step = if is_dir { "read" } else { "open" };
        path_error(step, path, &error)
    })
}

impl Session {
    /// The open file `uri`.
    pub fn overlay(&self, uri: &str) -> Option<&Overlay> {
        self.overlays.get(uri)
    }

    /// The text of the file `uri`: what the editor has if the file is
    /// open, and what is on disk otherwise.
    ///
    /// # Errors
    ///
    /// Returns Go's error when the file on disk cannot be read.
    pub fn text(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        if let Some(open) = self.overlays.get(uri) {
            return Ok(Cow::Borrowed(open.text()));
        }
        // The decoder has read the URI as that of a file.
        let path = protocol::path_of(uri).unwrap_or_default();
        // gopls looks at a file before it reads it.
        fs::metadata(&*path).map_err(|error| path_error("stat", &path, &error))?;
        read(&path).map(Cow::Owned)
    }

    /// The Go file `uri` as gopls parses it, in the text the editor
    /// has or else the one on disk. A file is parsed once for each
    /// text of it: as gopls does, the server takes a file on disk for
    /// unchanged until it is told otherwise.
    ///
    /// # Errors
    ///
    /// Go's, where the file is not open and cannot be read.
    pub fn go_file(&self, uri: &str) -> Result<Arc<golang::File>, String> {
        let stamp = self.stamp(uri);
        let kept = self.parses().get(uri, stamp);
        if let Some(file) = kept {
            return Ok(file);
        }
        let file = match self.overlays.get(uri) {
            Some(open) => golang::File::mapped(Cow::Borrowed(open.text()), Some(open.lines())),
            None => golang::File::mapped(self.text(uri)?, None),
        };
        let file = Arc::new(file);
        self.parses().keep(uri, stamp, &file);
        Ok(file)
    }

    /// The kept parses. Nothing panics while they are held, so a
    /// lock that another holder left broken still holds them whole.
    fn parses(&self) -> MutexGuard<'_, Parses> {
        self.parses.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The edit that puts `new` in place of `range` in the open file
    /// `uri`, or nothing if the file is not open.
    ///
    /// # Errors
    ///
    /// Returns why the text has no such range.
    pub fn splice<'a>(
        &self,
        uri: &str,
        range: Range,
        new: &'a str,
    ) -> Option<Result<Splice<'a>, MapError>> {
        let open = self.overlays.get(uri)?;
        let offsets = Mapper::with_lines(open.text(), open.lines()).range_offsets(range);
        Some(offsets.map(|(start, end)| Splice::at(start, end, new)))
    }

    /// Hands over the head of the open file `uri` and the comments
    /// of it that the `go` command reads, for a text that is about to
    /// change or go: what the views knew of the file.
    pub fn part_with(&mut self, uri: &str) -> Option<(Head, Marks)> {
        let open = self.overlays.get_mut(uri)?;
        // The comments stay, for an edit that keeps a text without
        // any as it is.
        let marks = open.marks().clone();
        open.head();
        Some((open.take_head(), marks))
    }

    /// Whether gopls takes the folder remembered as `place` for one it
    /// has a view of: it does for every URI it remembers, also for one
    /// that it remembers because no view holds it. gopls's `HasView`.
    pub fn has_view(&self, place: &str) -> bool {
        self.sought.contains_key(place)
    }

    /// Whether the editor has no file open.
    pub fn is_closed(&self) -> bool {
        self.overlays.is_empty()
    }

    /// The open files with their URIs, in the order of the URIs.
    pub fn open(&self) -> impl Iterator<Item = (&str, &Overlay)> {
        self.overlays.iter().map(|(uri, open)| (&**uri, open))
    }

    /// The URI of each open file, as the editor wrote it and with its
    /// path cleaned: under the clean one gopls looks for the view of
    /// the file when it diagnoses.
    pub fn places(&self) -> Vec<Placed> {
        let places = self.overlays.iter();
        places
            .map(|(uri, open)| (uri.clone(), open.place().into()))
            .collect()
    }

    /// The view gopls remembers for `uri`, by its number: nothing if
    /// it has not looked for one, and no number if it found none.
    pub fn sought(&self, uri: &str) -> Option<&Option<u32>> {
        self.sought.get(uri)
    }

    /// Remembers that the view with the number `view`, or none, was
    /// found for the file or the folder `uri`.
    pub fn remember(&mut self, uri: &str, view: Option<u32>) {
        self.sought.insert(uri.into(), view);
    }

    /// Remembers that a view was looked for the file `uri` and none
    /// found, unless one is remembered.
    pub fn seek(&mut self, uri: &str) {
        if !self.sought.contains_key(uri) {
            self.sought.insert(uri.into(), None);
        }
    }

    /// Forgets the view remembered for `uri`.
    pub fn lose(&mut self, uri: &str) {
        self.sought.remove(uri);
    }

    /// Forgets which views were looked for, as gopls does at the end
    /// of the session and when a folder goes.
    pub fn forget(&mut self) {
        self.sought.clear();
    }

    /// Takes in what happened to the files of `changes`, in order:
    /// the overlays of gopls's `DidModifyFiles`. The texts of the
    /// changes are taken out of them. It returns whether gopls works
    /// out its views anew after the changes: when the set of open
    /// files changed, when a file that decides the views was saved or
    /// changed on disk, and when a change to an open Go or assembly
    /// file changed the build constraints at its head.
    ///
    /// # Errors
    ///
    /// Returns gopls's error for the first change that does not fit the
    /// files that are open. The changes before it stay made.
    pub fn modify(&mut self, changes: &mut [Modification<'_>]) -> Result<bool, String> {
        let mut rebuilt = Vec::with_capacity(changes.len());
        for change in &mut *changes {
            rebuilt.push(self.update(change)?);
        }
        let regroups = |(change, rebuilt): (&Modification<'_>, bool)| match change.action {
            Action::Open(..) | Action::Close => true,
            Action::Save(_) | Action::OnDisk => is_module_file(change.uri),
            Action::Change(..) | Action::Edit(..) => rebuilt,
        };
        Ok(changes.iter().zip(rebuilt).any(regroups))
    }

    /// gopls's error for `change` if it does not fit the files that
    /// are open: a change to the text of a file that is not open, its
    /// save or its end, and a save with another text.
    pub fn refused(&self, change: &Modification<'_>) -> Option<String> {
        let uri = change.uri;
        match (&change.action, self.overlays.get(uri)) {
            (Action::Open(..) | Action::OnDisk, _) => None,
            (_, None) => Some(format!("updateOverlays: modifying unopened overlay {uri}")),
            (Action::Save(Some(text)), Some(open)) if text.as_bytes() != open.text() => {
                Some(format!("updateOverlays: overlay {uri} changed on save"))
            }
            (_, Some(_)) => None,
        }
    }

    /// Takes in one change: gopls's `updateOverlays`. It returns
    /// whether the change is one to the text of an open file that
    /// changed its build constraints.
    fn update(&mut self, change: &mut Modification<'_>) -> Result<bool, String> {
        if let Some(error) = self.refused(change) {
            return Err(error);
        }
        let uri = change.uri;
        self.editions += 1;
        let edition = self.editions;
        if matches!(
            change.action,
            Action::Save(_) | Action::Close | Action::OnDisk
        ) {
            self.on_disk.insert(uri.into(), edition);
        }
        let open = self.overlays.get_mut(uri);
        match (&mut change.action, open) {
            (Action::Open(version, text, kind), _) => {
                let place = protocol::cleaned(uri).unwrap_or_default();
                let text = mem::take(text);
                let overlay = Overlay::opened((*version, edition), text, *kind, place.into());
                self.overlays.insert(uri.into(), overlay);
            }
            // gopls then compares the text with the file anew.
            (Action::OnDisk, Some(open)) => open.compare_anew(),
            // A change that names no open file was refused.
            (_, None) => {}
            (Action::Close, Some(_)) => {
                self.overlays.remove(uri);
            }
            (action @ (Action::Change(..) | Action::Edit(..)), Some(open)) => {
                return Ok(open.rewrite(uri, action, edition));
            }
            (Action::Save(_), Some(open)) => open.is_saved(),
        }
        Ok(false)
    }
}

/// The session is where the type checker reads the files of a
/// package from.
impl Texts for Session {
    fn read(&self, uri: &str) -> Option<Cow<'_, [u8]>> {
        self.text(uri).ok()
    }

    fn stamp(&self, uri: &str) -> Stamp {
        let open = self.overlays.get(uri);
        let disk = || Stamp::Disk(self.on_disk.get(uri).copied().unwrap_or(0));
        open.map_or_else(disk, |open| Stamp::Open(open.edition()))
    }

    fn parsed(&self, uri: &str) -> Option<Arc<golang::File>> {
        self.go_file(uri).ok()
    }
}

/// The session is where a view reads its files from: an open file as
/// the editor has it, and any other from disk.
impl Source for Session {
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        self.text(uri)
    }

    fn language(&self, uri: &str) -> Option<Kind> {
        self.overlays.get(uri)?.kind()
    }

    /// An open file is there, and so is a file on disk that can be
    /// opened and is no directory. It is not read for that.
    fn exists(&self, uri: &str) -> bool {
        if self.overlays.contains_key(uri) {
            return true;
        }
        let path = protocol::path_of(uri).unwrap_or_default();
        let is_file = fs::metadata(&*path).is_ok_and(|found| !found.is_dir());
        is_file && File::open(&*path).is_ok()
    }
}
