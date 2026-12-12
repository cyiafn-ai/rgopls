//! A file the editor has open, and what can happen to a file: gopls's
//! `overlay` and its `file.Modification`.

use std::sync::OnceLock;
use std::{fs, mem};

use protocol::{Lines, Range};

use super::head::{self, Head, Marks};
use crate::kind::{Built, Kind};
use crate::views::constraint_file;

/// A file the editor has open: gopls's `overlay`.
#[derive(Debug)]
pub struct Overlay {
    /// The version the editor gave the text.
    version: i32,
    /// The number of the text among the texts the editor gave in
    /// this session: what was read from another text of the file does
    /// not hold for this one, whatever its version.
    edition: u64,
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

    /// The file as the editor opens it: the text `text` in the
    /// version and with the number of `numbers`, as a file of the
    /// kind `kind`, with `place` for its URI with a cleaned path.
    pub(super) const fn opened(
        numbers: (i32, u64),
        text: Vec<u8>,
        kind: Option<Kind>,
        place: Box<str>,
    ) -> Self {
        let (version, edition) = numbers;
        Self {
            version,
            edition,
            text,
            kind,
            place,
            saved: OnceLock::new(),
            head: OnceLock::new(),
            marks: OnceLock::new(),
            constraints: OnceLock::new(),
            lines: OnceLock::new(),
        }
    }

    /// The number of the text among the texts of the session.
    pub(super) const fn edition(&self) -> u64 {
        self.edition
    }

    /// The URI of the file with its path cleaned.
    pub(super) fn place(&self) -> &str {
        &self.place
    }

    /// The kind of file the editor said it is.
    pub(super) const fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// The head of the text, which is looked at again when asked for.
    pub(super) fn take_head(&mut self) -> Head {
        self.head.take().unwrap_or_default()
    }

    /// The editor saved the text: it is what the file on disk holds.
    pub(super) fn is_saved(&mut self) {
        self.saved = OnceLock::from(true);
    }

    /// The file changed on disk: gopls compares it with the text anew.
    pub(super) fn compare_anew(&mut self) {
        self.saved = OnceLock::new();
    }

    /// Makes the change `action`, one to the text, which gets the
    /// number `edition`, to this file at `uri`, and returns whether
    /// that changed what decides the systems the file is built for.
    pub(super) fn rewrite(&mut self, uri: &str, action: &mut Action<'_>, edition: u64) -> bool {
        self.edition = edition;
        // The kind the editor named, or else the one of the name:
        // gopls's `fileKind`.
        let named = || Kind::of_path(&protocol::path_of(uri).unwrap_or_default());
        let built = self.kind.or_else(named).and_then(Kind::built);
        let before = built.map(|kind| self.constraints(kind).to_vec());
        match action {
            Action::Change(version, text) => self.replace(*version, mem::take(text)),
            Action::Edit(version, edit) => {
                self.version = *version;
                self.edit(edit);
            }
            Action::Open(..) | Action::Save(_) | Action::Close | Action::OnDisk => {}
        }
        built.is_some_and(|kind| before.as_deref() != Some(self.constraints(kind)))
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
/// [`Session::splice`](super::session::Session::splice) finds the bytes of a range in the text as it is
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
