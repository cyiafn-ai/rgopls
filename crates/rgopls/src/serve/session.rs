//! The files of a session: the text of each file the editor has open,
//! and which view gopls found for which file. gopls's `cache.Session`
//! with its `overlayFS` and its `viewMap`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::mem;
use std::sync::OnceLock;

use protocol::{Lines, MapError, Mapper, Range};

use super::head::{self, Head, Marks};
use crate::kind::{Built, Kind};
use crate::oserror::path_error;
use crate::views::{Source, constraint_file};

/// The URI of an open file as the editor wrote it, and with its path
/// cleaned.
pub type Placed = (Box<str>, Box<str>);

/// A file the editor has open: gopls's `overlay`.
#[derive(Debug)]
pub struct Overlay {
    /// The version the editor gave the text.
    version: i32,
    /// The text.
    text: Vec<u8>,
    /// The kind of file the editor said it is, if gopls knows the
    /// language it named.
    kind: Option<Kind>,
    /// The URI of the file with its path cleaned, under which gopls
    /// remembers that no view holds the file.
    place: Box<str>,
    /// Whether the text is what the file on disk holds, once that is
    /// known: the editor saved it, or the two were compared.
    saved: OnceLock<bool>,
    /// The head of the text as a Go file, once it was looked at.
    head: OnceLock<Head>,
    /// The comments of the text that the `go` command reads, once
    /// they were looked for.
    marks: OnceLock<Marks>,
    /// What decides the systems the text is built for, once it was
    /// looked for: `views::constraint_file`.
    constraints: OnceLock<Vec<u8>>,
    /// Where the lines of the text start, once a range was looked for
    /// in it. An edit of a range keeps the table up to date, so a text
    /// is read for it once and not again after every change.
    lines: OnceLock<Lines>,
}

impl Overlay {
    /// The version the editor gave the text.
    pub const fn version(&self) -> i32 {
        self.version
    }

    /// The text.
    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// Where the lines of the text start. The text is read for them
    /// once, and an edit of a range keeps them up to date.
    pub fn lines(&self) -> &Lines {
        self.lines.get_or_init(|| Lines::of(&self.text))
    }

    /// Whether the text is what the file at `path` holds on disk: the
    /// editor saved it, or the two are the same. gopls's
    /// `SameContentsOnDisk`, which it works out with every change.
    /// Here the file is read when the answer is first needed for a
    /// text.
    pub fn is_on_disk(&self, path: &str) -> bool {
        *self.saved.get_or_init(|| self.equals(path))
    }

    /// Whether the text is that of the file at `path` on disk right
    /// now, whatever the editor saved.
    pub fn equals(&self, path: &str) -> bool {
        fs::read(path).is_ok_and(|disk| disk == self.text)
    }

    /// The head of the text as a Go file: its package clause and its
    /// imports. The text is parsed once for each version of it.
    pub fn head(&self) -> &Head {
        self.head.get_or_init(|| Head::of(&self.text))
    }

    /// The comments of the text that the `go` command reads.
    pub fn marks(&self) -> &Marks {
        self.marks.get_or_init(|| head::marks(&self.text))
    }

    /// Where the package clause of the file names the package, if the
    /// parser finds a name.
    pub fn package_name(&self) -> Option<Range> {
        self.head().name_at()
    }

    /// What decides the systems the text is built for as a file of
    /// the kind `kind`.
    fn constraints(&self, kind: Built) -> &[u8] {
        self.constraints
            .get_or_init(|| constraint_file(kind, &self.text))
    }

    /// Forgets what was read from the text, which has changed.
    fn stale(&mut self) {
        self.saved = OnceLock::new();
        self.head = OnceLock::new();
        self.marks = OnceLock::new();
        self.constraints = OnceLock::new();
    }

    /// Makes `edit` in place: the bytes after the edit move, and
    /// nothing is copied or read again but the new bytes. An edit past
    /// the end of the text ends there.
    fn edit(&mut self, edit: &Splice<'_>) {
        let end = edit.end.min(self.text.len());
        let start = edit.start.min(end);
        self.text.splice(start..end, edit.new.bytes());
        if let Some(lines) = self.lines.get_mut() {
            lines.replaced(&self.text, start, end, edit.new.len());
        }
        // A text without a comment the `go` command reads has none
        // after an edit that wrote nothing of one.
        let unmarked = self.marks.get().is_some_and(Vec::is_empty);
        let still = unmarked && !head::edit_may_mark(&self.text, start, edit.new.len());
        self.stale();
        if still {
            self.marks = OnceLock::from(Marks::new());
        }
    }

    /// Takes the text `text` in the version `version`.
    fn replace(&mut self, version: i32, text: Vec<u8>) {
        self.version = version;
        self.text = text;
        self.lines = OnceLock::new();
        self.stale();
    }
}

/// An edit of an open file: new text in place of a range of its bytes.
/// [`Session::splice`] finds the bytes of a range in the text as it is
/// then.
#[derive(Debug)]
pub struct Splice<'a> {
    /// The offset of the first byte that goes.
    start: usize,
    /// The offset after the last byte that goes.
    end: usize,
    /// What comes in their place.
    new: &'a str,
}

impl<'a> Splice<'a> {
    /// The edit that puts `new` in place of the bytes from `start` up to
    /// `end`.
    pub const fn at(start: usize, end: usize, new: &'a str) -> Self {
        Self { start, end, new }
    }
}

/// What happened to a file: gopls's `file.Action`, with what comes with
/// each.
#[derive(Debug)]
pub enum Action<'a> {
    /// The editor opened it with this version and text, as a file of
    /// this kind if it named a language gopls knows.
    Open(i32, Vec<u8>, Option<Kind>),
    /// The editor changed it to this version and text.
    Change(i32, Vec<u8>),
    /// The editor changed it to this version with one edit.
    Edit(i32, Splice<'a>),
    /// The editor saved it, and may say with what text.
    Save(Option<&'a str>),
    /// The editor closed it.
    Close,
    /// It was created, changed or deleted on disk.
    OnDisk,
}

/// One thing that happened to the file `uri`: gopls's
/// `file.Modification`.
#[derive(Debug)]
pub struct Modification<'a> {
    /// The file, as the editor names it.
    pub uri: &'a str,
    /// What happened to it.
    pub action: Action<'a>,
}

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
            return Ok(Cow::Borrowed(&open.text));
        }
        // The decoder has read the URI as that of a file.
        let path = protocol::path_of(uri).unwrap_or_default();
        // gopls looks at a file before it reads it.
        fs::metadata(&*path).map_err(|error| path_error("stat", &path, &error))?;
        read(&path).map(Cow::Owned)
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
        let offsets = Mapper::with_lines(&open.text, open.lines()).range_offsets(range);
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
        Some((open.head.take().unwrap_or_default(), marks))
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
            .map(|(uri, open)| (uri.clone(), open.place.clone()))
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

    /// Makes the change `action`, one to the text, to the open file
    /// `open` at `uri`, and returns whether that changed what decides
    /// the systems the file is built for.
    fn rewrite(open: &mut Overlay, uri: &str, action: &mut Action<'_>) -> bool {
        // The kind the editor named, or else the one of the name:
        // gopls's `fileKind`.
        let named = || Kind::of_path(&protocol::path_of(uri).unwrap_or_default());
        let built = open.kind.or_else(named).and_then(Kind::built);
        let before = built.map(|kind| open.constraints(kind).to_vec());
        match action {
            Action::Change(version, text) => open.replace(*version, mem::take(text)),
            Action::Edit(version, edit) => {
                open.version = *version;
                open.edit(edit);
            }
            Action::Open(..) | Action::Save(_) | Action::Close | Action::OnDisk => {}
        }
        built.is_some_and(|kind| before.as_deref() != Some(open.constraints(kind)))
    }

    /// gopls's error for `change` if it does not fit the files that
    /// are open: a change to the text of a file that is not open, its
    /// save or its end, and a save with another text.
    pub fn refused(&self, change: &Modification<'_>) -> Option<String> {
        let uri = change.uri;
        match (&change.action, self.overlays.get(uri)) {
            (Action::Open(..) | Action::OnDisk, _) => None,
            (_, None) => Some(format!("updateOverlays: modifying unopened overlay {uri}")),
            (Action::Save(Some(text)), Some(open)) if text.as_bytes() != open.text.as_slice() => {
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
        let open = self.overlays.get_mut(uri);
        match (&mut change.action, open) {
            (Action::Open(version, text, kind), _) => {
                let place = protocol::cleaned(uri).unwrap_or_default();
                let overlay = Overlay {
                    version: *version,
                    text: mem::take(text),
                    kind: *kind,
                    place: place.into(),
                    saved: OnceLock::new(),
                    head: OnceLock::new(),
                    marks: OnceLock::new(),
                    constraints: OnceLock::new(),
                    lines: OnceLock::new(),
                };
                self.overlays.insert(uri.into(), overlay);
            }
            // gopls then compares the text with the file anew.
            (Action::OnDisk, Some(open)) => open.saved = OnceLock::new(),
            // A change that names no open file was refused.
            (_, None) => {}
            (Action::Close, Some(_)) => {
                self.overlays.remove(uri);
            }
            (action @ (Action::Change(..) | Action::Edit(..)), Some(open)) => {
                return Ok(Self::rewrite(open, uri, action));
            }
            (Action::Save(_), Some(open)) => open.saved = OnceLock::from(true),
        }
        Ok(false)
    }
}

/// The session is where a view reads its files from: an open file as
/// the editor has it, and any other from disk.
impl Source for Session {
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        self.text(uri)
    }

    fn language(&self, uri: &str) -> Option<Kind> {
        self.overlays.get(uri)?.kind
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
