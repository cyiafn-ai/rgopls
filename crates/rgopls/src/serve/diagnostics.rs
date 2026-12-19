//! What is wrong with the files, as the editor is told with
//! `textDocument/publishDiagnostics`. gopls's `fileDiagnostics` and
//! the functions of `internal/server/diagnostics.go` that keep them:
//! what each view says of a file and what is said of a file no view
//! has a package for are kept apart, and a file is told of when what
//! they say together changes, or when the file itself changed.

use std::collections::BTreeMap;
use std::env::consts::{ARCH, OS};
use std::io::Write;
use std::mem;
use std::sync::Arc;

use gocheck::Code;
use protocol::{Position, Range};

use super::overlay::Overlay;
use super::server::Server;
use super::view::View;
use crate::platform;
use crate::views;

/// The method that tells an editor what is wrong with a file.
const PUBLISH: &str = "textDocument/publishDiagnostics";

/// The severity of an error and of a warning.
pub const ERROR: u8 = 1;
pub const WARNING: u8 = 2;

/// Who finds what the `go` command says is wrong: gopls's `ListError`.
pub const LIST: &str = "go list";

/// Who finds what the parser refuses: gopls's `ParseError`.
pub const SYNTAX: &str = "syntax";

/// Who finds what the type checker refuses: gopls's `TypeError`.
pub const COMPILER: &str = "compiler";

/// The tag of a diagnostic about something that is not needed, which
/// editors show faded: the protocol's `Unnecessary`.
const UNNECESSARY: u8 = 1;

/// The package of gopls that documents the codes of the checker.
const CODES: &str = "golang.org/x/tools/internal/typesinternal";

/// Marks the file `uri` as one whose diagnostics the editor is to get
/// with the next diagnosis, changed or not. gopls's
/// `mustPublishDiagnostics`.
pub fn owe<W>(server: &mut Server<W>, uri: &str) {
    if let Some(told) = server.told.get_mut(uri) {
        told.must = true;
        return;
    }
    let told = Told {
        must: true,
        ..Told::default()
    };
    server.told.insert(uri.into(), told);
}

/// Appends `position` to `out` as JSON.
pub fn write_position(out: &mut String, position: Position) {
    out.push_str("{\"line\":");
    json::write_int(out, i64::from(position.line));
    out.push_str(",\"character\":");
    json::write_int(out, i64::from(position.character));
    out.push('}');
}

/// Appends `range` to `out` as JSON.
pub fn write_range(out: &mut String, range: Range) {
    out.push_str("{\"start\":");
    write_position(out, range.start);
    out.push_str(",\"end\":");
    write_position(out, range.end);
    out.push('}');
}

/// Appends one edit as gopls's `TextEdit` writes it: range first.
pub fn write_edit(out: &mut String, range: Range, text: &str) {
    out.push_str("{\"range\":");
    write_range(out, range);
    out.push_str(",\"newText\":");
    json::write_str(out, text);
    out.push('}');
}

/// The kind of error the type checker found and where the editor
/// reads about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coded {
    /// The kind.
    pub code: Code,
    /// The site of the setting `linkTarget`.
    pub site: Arc<str>,
}

/// Another place a diagnostic is about: the protocol's
/// `DiagnosticRelatedInformation`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Related {
    /// The URI of the file.
    pub uri: Arc<str>,
    /// Where in the file.
    pub range: Range,
    /// What the place has to do with it.
    pub message: String,
}

/// One thing that is wrong with a file: gopls's `cache.Diagnostic`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Where in the file.
    pub range: Range,
    /// How bad it is: [`ERROR`] or [`WARNING`].
    pub severity: u8,
    /// Who found it: `go list`, `syntax` or `go.work file`.
    pub source: &'static str,
    /// What is wrong.
    pub message: String,
    /// The fixes gopls sends along for the editor to send back when
    /// it asks for the code actions of the place: JSON, or nothing.
    /// gopls's `BundledFixes`.
    pub data: String,
    /// The kind of error, for one the type checker found.
    pub code: Option<Coded>,
    /// The other places it is about.
    pub related: Vec<Related>,
}

impl Diagnostic {
    /// A diagnostic at `range` of the severity `severity`, found by
    /// `source`, that says `message` and no more.
    pub const fn new(range: Range, severity: u8, source: &'static str, message: String) -> Self {
        Self {
            range,
            severity,
            source,
            message,
            data: String::new(),
            code: None,
            related: Vec::new(),
        }
    }

    /// What gopls sorts the diagnostics of a file by.
    fn key(&self) -> ([u32; 4], &str, &str) {
        let (start, end) = (self.range.start, self.range.end);
        let range = [start.line, start.character, end.line, end.character];
        (range, self.source, &self.message)
    }

    /// Appends the diagnostic to `out` as JSON, with its message
    /// trimmed as gopls trims it.
    fn write(&self, out: &mut String) {
        out.push_str("{\"range\":");
        write_range(out, self.range);
        out.push_str(",\"severity\":");
        json::write_int(out, i64::from(self.severity));
        if let Some(coded) = &self.code {
            let name = coded.code.name();
            out.push_str(",\"code\":");
            json::write_str(out, name);
            out.push_str(",\"codeDescription\":{\"href\":");
            json::write_str(out, &format!("https://{}/{CODES}#{name}", coded.site));
            out.push('}');
        }
        out.push_str(",\"source\":");
        json::write_str(out, self.source);
        out.push_str(",\"message\":");
        let trimmed = gounicode::trim_space(self.message.as_bytes());
        json::write_str(out, str::from_utf8(trimmed).unwrap_or(&self.message));
        if self.unnecessary() {
            out.push_str(",\"tags\":[");
            json::write_int(out, i64::from(UNNECESSARY));
            out.push(']');
        }
        self.write_related(out);
        if !self.data.is_empty() {
            out.extend([",\"data\":", &self.data]);
        }
        out.push('}');
    }

    /// Whether the diagnostic is about something that is not needed:
    /// a variable or an import that nothing uses.
    fn unnecessary(&self) -> bool {
        let code = self.code.as_ref().map(|coded| coded.code);
        matches!(code, Some(Code::UnusedVar | Code::UnusedImport))
    }

    /// Appends the other places the diagnostic is about to `out` as
    /// a member of its JSON, if it has any.
    fn write_related(&self, out: &mut String) {
        for (place, related) in self.related.iter().enumerate() {
            out.push_str(if place == 0 {
                ",\"relatedInformation\":["
            } else {
                ","
            });
            out.push_str("{\"location\":{\"uri\":");
            json::write_str(out, &related.uri);
            out.push_str(",\"range\":");
            write_range(out, related.range);
            out.push_str("},\"message\":");
            json::write_str(out, &related.message);
            out.push('}');
        }
        if !self.related.is_empty() {
            out.push(']');
        }
    }
}

/// What is said of the files, by the URIs of the files: what one
/// diagnosis found.
pub type Report = BTreeMap<String, Vec<Diagnostic>>;

/// What a view said last of one file: gopls's `viewDiagnostics`.
#[derive(Debug)]
struct Said {
    /// The number of the view.
    view: u32,
    /// The number the state of the view had when it said so.
    snapshot: u64,
    /// The version the file had then. What a view says holds for one
    /// version of a file.
    version: i32,
    /// What it said.
    diagnostics: Vec<Diagnostic>,
}

/// A view that is still there and what it said of one file.
type Live<'a> = (&'a View, &'a [Diagnostic]);

/// What is said of one file: gopls's `fileDiagnostics`.
#[derive(Debug, Default)]
pub struct Told {
    /// The diagnostics the editor has of the file, as the JSON text
    /// they were sent as. A file starts with none.
    published: String,
    /// Whether the editor is to get the diagnostics again although
    /// they are the same: the file changed since they were sent.
    must: bool,
    /// What each view said last.
    by_view: Vec<Said>,
    /// The number of the change after which `orphaned` was said.
    orphaned_at: u64,
    /// What is said of the file because no view has a package for it.
    orphaned: Vec<Diagnostic>,
}

/// What sets the diagnostics of `view` apart when it builds for
/// another system or processor than the server runs on, such as
/// ` [darwin,arm64]`, and nothing otherwise.
fn suffix(view: &View) -> String {
    let (goos, goarch) = view.port();
    let mut words = Vec::new();
    if goos != platform::goos(OS) {
        words.push(goos);
    }
    if goarch != platform::goarch(ARCH) {
        words.push(goarch);
    }
    if words.is_empty() {
        String::new()
    } else {
        format!(" [{}]", words.join(","))
    }
}

/// What the views that are still there say of the file `uri` in its
/// version `version`, by those of them that may hold the file, or by
/// all of them if none may.
fn chosen<'a, W>(server: &'a Server<W>, uri: &str, version: i32, told: &'a Told) -> Vec<Live<'a>> {
    let find = |id: u32| server.views.iter().find(|view| view.id == id);
    // What a view said holds for the version it was said of.
    let said = told.by_view.iter().filter(|said| said.version == version);
    let live: Vec<Live<'_>> = said
        .filter_map(|said| Some((find(said.view)?, said.diagnostics.as_slice())))
        .collect();
    let definitions: Vec<&views::Definition> =
        live.iter().map(|(view, _)| &view.definition).collect();
    let relevant = views::relevant(&server.session, uri, &definitions);
    if relevant.is_empty() {
        return live;
    }
    let pick = |place: usize| live.get(place).copied();
    relevant.into_iter().filter_map(pick).collect()
}

/// The diagnostics of the file `uri` in its version `version` as the
/// editor is to have them, JSON text without the brackets around the
/// list: what is said of the file without a view, and what the views
/// that may hold it say, each thing once, in order. gopls's
/// `publishFileDiagnosticsLocked` up to the sending.
fn rendered<W>(server: &Server<W>, uri: &str, version: i32, told: &Told) -> String {
    // Each diagnostic once, under the first of the suffixes of its
    // views in order: none, if a view for this machine has it or it is
    // said without a view.
    let mut unique: Vec<(&Diagnostic, String)> = Vec::new();
    let orphaned = told.orphaned.iter().map(|orphan| (orphan, String::new()));
    let chosen = chosen(server, uri, version, told);
    let by_views = chosen.into_iter().flat_map(|(view, diagnostics)| {
        let suffix = suffix(view);
        diagnostics.iter().map(move |said| (said, suffix.clone()))
    });
    for (diagnostic, suffix) in orphaned.chain(by_views) {
        match unique.iter_mut().find(|(known, _)| *known == diagnostic) {
            Some((_, known)) if suffix < *known => *known = suffix,
            Some(_) => {}
            None => unique.push((diagnostic, suffix)),
        }
    }
    let mut ready: Vec<Diagnostic> = unique
        .into_iter()
        .map(|(diagnostic, suffix)| Diagnostic {
            message: format!("{}{suffix}", diagnostic.message),
            ..diagnostic.clone()
        })
        .collect();
    ready.sort_by(|one, other| one.key().cmp(&other.key()));
    let mut text = String::new();
    for (place, diagnostic) in ready.iter().enumerate() {
        if place > 0 {
            text.push(',');
        }
        diagnostic.write(&mut text);
    }
    text
}

/// Sends the editor the diagnostics `list` of the file `uri`, JSON
/// text without the brackets, with the version of the file if it has
/// one.
fn send<W: Write>(server: &Server<W>, uri: &str, version: i32, list: &str) {
    let sent = server.link.conn.notify(PUBLISH, |out| {
        out.push_str("{\"uri\":");
        json::write_str(out, uri);
        // An editor that sends no version sends 0, and so does gopls
        // for a file that is not open: it leaves the 0 out.
        if version != 0 {
            out.push_str(",\"version\":");
            json::write_int(out, i64::from(version));
        }
        out.push_str(",\"diagnostics\":[");
        out.push_str(list);
        out.push_str("]}");
    });
    // gopls gives up the diagnosis when it cannot send, and nothing
    // more can be sent then anyway.
    drop(sent);
}

/// Sends the editor what is said of the file `uri` in its version
/// `version`, if that is not what the editor has or the file is owed
/// its diagnostics.
fn publish<W: Write>(server: &Server<W>, uri: &str, version: i32, told: &mut Told) {
    // What a view said goes with the view.
    let live = |said: &Said| server.views.iter().any(|view| view.id == said.view);
    told.by_view.retain(live);
    let list = rendered(server, uri, version, told);
    if list == told.published && !told.must {
        return;
    }
    send(server, uri, version, &list);
    told.published = list;
    told.must = false;
}

/// The version the editor has of the file `uri`, which is 0 for a
/// file that is not open.
fn version<W>(server: &Server<W>, uri: &str) -> i32 {
    server.session.overlay(uri).map_or(0, Overlay::version)
}

/// Looks at every file something was ever said of, and at every file
/// of `report`, with what the report says of the file if it says
/// anything: `on` takes that in and tells the editor.
fn revise<W, F>(server: &mut Server<W>, mut report: Report, mut on: F)
where
    F: FnMut(&Server<W>, &str, &mut Told, Option<Vec<Diagnostic>>),
{
    // The files are taken out while the server is read for each.
    let mut store = mem::take(&mut server.told);
    for uri in report.keys() {
        if !store.contains_key(uri.as_str()) {
            store.insert(uri.as_str().into(), Told::default());
        }
    }
    for (uri, told) in &mut store {
        on(server, uri, told, report.remove(&**uri));
    }
    server.told = store;
}

/// Takes in what the view at `place` says of the files after a
/// diagnosis of it, `report`, and tells the editor of every file that
/// this changes or that is owed its diagnostics: gopls's
/// `updateDiagnostics`. After a diagnosis that is `last`, the whole
/// one, the view says nothing of a file the report leaves out, and
/// has read every file something is said of.
pub fn update<W: Write>(server: &mut Server<W>, place: usize, report: Report, last: bool) {
    let Some((view, snapshot)) = server.views.get(place).map(|view| (view.id, view.snapshot))
    else {
        return;
    };
    revise(server, report, |server, uri, told, says| {
        let Some(says) = says.or_else(|| last.then(Vec::new)) else {
            return;
        };
        let known = told.by_view.iter().position(|said| said.view == view);
        let before = known.and_then(|known| told.by_view.get(known));
        let mut version = before.map_or(0, |said| said.version);
        // What a view said of a newer state of itself stands.
        let stale = |said: &Said| said.snapshot < snapshot || (said.snapshot == snapshot && last);
        if before.is_none_or(stale) {
            version = self::version(server, uri);
            let said = Said {
                view,
                snapshot,
                version,
                diagnostics: says,
            };
            match known.and_then(|known| told.by_view.get_mut(known)) {
                Some(old) => *old = said,
                None => told.by_view.push(said),
            }
        }
        publish(server, uri, version, told);
    });
    if last {
        let files: Vec<Box<str>> = files(server).map(Into::into).collect();
        if let Some(view) = server.views.get_mut(place) {
            view.read.extend(files);
        }
    }
}

/// Tells the editor of every file that is owed its diagnostics, or
/// whose diagnostics change because a view that said something went,
/// after the diagnosis of a view that went meanwhile: gopls takes in
/// what such a view says of the files of `report` and drops it at
/// once, as it does with what any view that went said.
pub fn update_gone<W: Write>(server: &mut Server<W>, report: Report) {
    revise(server, report, |server, uri, told, _| {
        publish(server, uri, version(server, uri), told);
    });
}

/// Takes in what is said of the open files that no view has a package
/// for, `report`, after the change with the number `change`, and
/// tells the editor of every file that this changes or that is owed
/// its diagnostics: gopls's `updateOrphanedFileDiagnostics`. What was
/// said of a file after an earlier change and not now is said no
/// more.
pub fn update_orphans<W: Write>(server: &mut Server<W>, change: u64, report: Report) {
    revise(server, report, |server, uri, told, says| {
        match says {
            Some(says) if told.orphaned_at <= change => {
                told.orphaned_at = change;
                told.orphaned = says;
            }
            None if told.orphaned_at < change => told.orphaned.clear(),
            Some(_) | None => {}
        }
        publish(server, uri, version(server, uri), told);
    });
}

/// The URIs of the files something was ever said of, or that are owed
/// their diagnostics.
pub fn files<W>(server: &Server<W>) -> impl Iterator<Item = &str> {
    server.told.keys().map(|uri| &**uri)
}
