//! The files of a session: the text of each file the editor has open,
//! and which files the server was told of. gopls's `cache.Session` with
//! its `overlayFS`, without views.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::mem;
use std::sync::OnceLock;

use gosyntax::parser::{self, Mode};
use protocol::{Lines, MapError, Mapper, Range};

use crate::kind::Kind;
use crate::oserror::path_error;
use crate::views::Source;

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
    /// Where the name of the package is, once it was looked for.
    name: OnceLock<Option<Range>>,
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

    /// Where the package clause of the file names the package, if the
    /// parser finds a name: gopls's `orphanedFileDiagnosticRange`.
    ///
    /// The text is parsed once for each version of it.
    pub fn package_name(&self) -> Option<Range> {
        *self.name.get_or_init(|| named(&self.text))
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
        self.name = OnceLock::new();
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

/// Where the Go source `text` names its package.
fn named(text: &[u8]) -> Option<Range> {
    // The mode gopls reads the head of a file in: its `parsego.Header`.
    let head = Mode::ALL_ERRORS | Mode::PARSE_COMMENTS | Mode::IMPORTS_ONLY;
    let parsed = parser::parse_file(text, head);
    let name = parsed.tree.get(parsed.tree.file().name?);
    let (start, end) = (name.pos.offset(), name.end().offset());
    // A position counts from the start of its line, and no name ends
    // a line: the text up to the name places it as the whole text does,
    // without a look at the lines that follow.
    Mapper::new(text.get(..end)?).offset_range(start, end).ok()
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
    /// The URIs gopls has looked for a view of, which it remembers
    /// also when it found none: the keys of its `viewMap`.
    sought: HashSet<Box<str>>,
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
        let lines = open.lines.get_or_init(|| Lines::of(&open.text));
        let offsets = Mapper::with_lines(&open.text, lines).range_offsets(range);
        Some(offsets.map(|(start, end)| Splice::at(start, end, new)))
    }

    /// Whether gopls takes the folder remembered as `place` for one it
    /// has a view of: it does for every URI it remembers, also for one
    /// that it remembers because no view holds it. gopls's `HasView`.
    pub fn has_view(&self, place: &str) -> bool {
        self.sought.contains(place)
    }

    /// Whether the editor has no file open.
    pub fn is_closed(&self) -> bool {
        self.overlays.is_empty()
    }

    /// Remembers that a view was looked for the file `uri`, or that
    /// the folder `uri`, a URI with its path cleaned, has one.
    pub fn seek(&mut self, uri: &str) {
        if !self.sought.contains(uri) {
            self.sought.insert(uri.into());
        }
    }

    /// Looks for the view of every open file, as gopls does when it
    /// diagnoses the files no view holds.
    pub fn seek_open(&mut self) {
        for open in self.overlays.values() {
            if !self.sought.contains(&*open.place) {
                self.sought.insert(open.place.clone());
            }
        }
    }

    /// Forgets which views were looked for, as gopls does at the end
    /// of the session and when a folder goes.
    pub fn forget(&mut self) {
        self.sought.clear();
    }

    /// Takes in what happened to the files of `changes`, in order.
    /// gopls's `DidModifyFiles`. The texts of the changes are taken out
    /// of them.
    ///
    /// # Errors
    ///
    /// Returns gopls's error for the first change that does not fit the
    /// files that are open. The changes before it stay made.
    pub fn modify(&mut self, changes: &mut [Modification<'_>]) -> Result<(), String> {
        for change in &mut *changes {
            self.update(change)?;
        }
        // gopls works out its views anew when the set of open files
        // changes, or a file that decides them, and with that forgets
        // which views it looked for.
        let regroups = |change: &Modification<'_>| match change.action {
            Action::Open(..) | Action::Close => true,
            Action::Save(_) | Action::OnDisk => is_module_file(change.uri),
            // gopls also does when the build constraints of an open
            // file change, which is not built: see `CLAUDE.md`.
            Action::Change(..) | Action::Edit(..) => false,
        };
        if changes.iter().any(regroups) {
            self.sought.clear();
        }
        for change in changes {
            self.seek(change.uri);
        }
        Ok(())
    }

    /// Takes in one change: gopls's `updateOverlays`.
    fn update(&mut self, change: &mut Modification<'_>) -> Result<(), String> {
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
                    name: OnceLock::new(),
                    lines: OnceLock::new(),
                };
                self.overlays.insert(uri.into(), overlay);
            }
            (Action::OnDisk, _) => {}
            (_, None) => return Err(format!("updateOverlays: modifying unopened overlay {uri}")),
            (Action::Close, Some(_)) => {
                self.overlays.remove(uri);
            }
            (Action::Change(version, text), Some(open)) => {
                open.version = *version;
                open.text = mem::take(text);
                open.name = OnceLock::new();
                open.lines = OnceLock::new();
            }
            (Action::Edit(version, edit), Some(open)) => {
                open.version = *version;
                open.edit(edit);
            }
            (Action::Save(Some(text)), Some(open)) if text.as_bytes() != open.text.as_slice() => {
                return Err(format!("updateOverlays: overlay {uri} changed on save"));
            }
            (Action::Save(_), Some(_)) => {}
        }
        Ok(())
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
