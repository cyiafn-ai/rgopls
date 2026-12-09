//! What is wrong with the files, as the editor is told with
//! `textDocument/publishDiagnostics`. gopls's
//! `internal/server/diagnostics.go`: what each view says of a file is
//! kept, and a file is told of when what the views say of it changes.
//! The files that no view holds go their own way, as long as the
//! session has no view.

use std::collections::BTreeMap;
use std::env::consts::{ARCH, OS};
use std::io::Write;
use std::mem;

use protocol::{Position, Range};

use super::server::Server;
use super::session::Overlay;
use super::view::View;
use crate::platform;
use crate::views;

/// The method that tells an editor what is wrong with a file.
const PUBLISH: &str = "textDocument/publishDiagnostics";

/// Marks the file `uri` as one whose diagnostics the editor is to get
/// with the next diagnosis, changed or not. gopls's
/// `mustPublishDiagnostics`.
pub fn owe<W>(server: &mut Server<W>, uri: &str) {
    if !server.owed.contains(uri) {
        server.owed.insert(uri.into());
    }
}

/// Appends `position` to `out` as JSON.
fn write_position(out: &mut String, position: Position) {
    out.push_str("{\"line\":");
    json::write_int(out, i64::from(position.line));
    out.push_str(",\"character\":");
    json::write_int(out, i64::from(position.character));
    out.push('}');
}

/// One thing that is wrong with a file, an error: gopls's
/// `cache.Diagnostic`, of which this keeps what the views say before
/// any package is loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Where in the file.
    pub range: Range,
    /// Who found it: `go list`, `syntax` or `go.work file`.
    pub source: &'static str,
    /// What is wrong.
    pub message: String,
}

impl Diagnostic {
    /// What gopls sorts the diagnostics of a file by.
    fn key(&self) -> ([u32; 4], &str, &str) {
        let (start, end) = (self.range.start, self.range.end);
        let range = [start.line, start.character, end.line, end.character];
        (range, self.source, &self.message)
    }
}

/// What the views say of the files, by the URIs of the files: what one
/// diagnosis of a view found.
pub type Report = BTreeMap<String, Vec<Diagnostic>>;

/// The number of a view and what it said last of one file.
type Said = (u32, Vec<Diagnostic>);

/// A view that is still there and what it said of one file.
type Live<'a> = (&'a View, &'a [Diagnostic]);

/// What the views say of one file: gopls's `fileDiagnostics`.
#[derive(Debug, Default)]
pub struct Told {
    /// The diagnostics the editor has of the file, as the JSON text
    /// they were sent as. A file starts with none.
    published: String,
    /// What each view said last, by the number of the view.
    by_view: Vec<Said>,
}

/// The severity of an error and of a warning.
const ERROR: u8 = 1;
const WARNING: u8 = 2;

/// Appends to `out` a diagnostic of `severity` at `range`, found by
/// `source`, with `message`, which gopls trims.
fn write_diagnostic(out: &mut String, range: Range, severity: u8, source: &str, message: &str) {
    out.push_str("{\"range\":{\"start\":");
    write_position(out, range.start);
    out.push_str(",\"end\":");
    write_position(out, range.end);
    out.push_str("},\"severity\":");
    json::write_int(out, i64::from(severity));
    out.push_str(",\"source\":");
    json::write_str(out, source);
    out.push_str(",\"message\":");
    let trimmed = gounicode::trim_space(message.as_bytes());
    json::write_str(out, str::from_utf8(trimmed).unwrap_or(message));
    out.push('}');
}

/// Appends to `out` the one thing that is wrong with the Go file at
/// `path` that no view holds, said at `range`: gopls's
/// `OrphanedFileDiagnostics`.
fn write_orphan(out: &mut String, path: &str, range: Range) {
    let message = format!(
        "No active builds contain {path}: consider opening a new workspace folder containing it"
    );
    write_diagnostic(out, range, WARNING, "go list", &message);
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

/// The diagnostics of the file `uri` as the editor is to have them,
/// JSON text without the brackets around the list: what the views
/// that may hold the file say of it, each thing once, in order.
/// gopls's `publishFileDiagnosticsLocked` up to the sending.
fn rendered<W>(server: &Server<W>, uri: &str, told: &Told) -> String {
    let find = |id: u32| server.views.iter().find(|view| view.id == id);
    let said = told.by_view.iter();
    let live: Vec<Live<'_>> = said
        .filter_map(|(id, diagnostics)| Some((find(*id)?, diagnostics.as_slice())))
        .collect();
    let definitions: Vec<&views::Definition> =
        live.iter().map(|(view, _)| &view.definition).collect();
    let relevant = views::relevant(&server.session, uri, &definitions);
    // A file that no view is for is told what every view says.
    let chosen: Vec<usize> = if relevant.is_empty() {
        (0..live.len()).collect()
    } else {
        relevant
    };
    // Each diagnostic once, under the first of the suffixes of its
    // views in order: none, if a view for this machine has it.
    let mut unique: Vec<(&Diagnostic, String)> = Vec::new();
    for &(view, diagnostics) in chosen.iter().filter_map(|&place| live.get(place)) {
        let suffix = suffix(view);
        for diagnostic in diagnostics {
            match unique.iter_mut().find(|(known, _)| *known == diagnostic) {
                Some((_, known)) if suffix < *known => known.clone_from(&suffix),
                Some(_) => {}
                None => unique.push((diagnostic, suffix.clone())),
            }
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
        let Diagnostic {
            range,
            source,
            message,
        } = diagnostic;
        write_diagnostic(&mut text, *range, ERROR, source, message);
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

/// Takes in what the view with the number `view` says of the files
/// after a diagnosis of it, `report`, and tells the editor of every
/// file whose diagnostics that changes: gopls's `updateDiagnostics`
/// for a diagnosis that is final. Of a file the view was not asked
/// about it now says nothing.
pub fn update<W: Write>(server: &mut Server<W>, view: u32, mut report: Report) {
    for uri in report.keys() {
        if !server.told.contains_key(uri.as_str()) {
            server.told.insert(uri.as_str().into(), Told::default());
        }
    }
    let files: Vec<Box<str>> = server.told.keys().cloned().collect();
    for uri in files {
        let says = report.remove(&*uri).unwrap_or_default();
        let Some(told) = server.told.get_mut(&*uri) else {
            continue;
        };
        match told.by_view.iter_mut().find(|(known, _)| *known == view) {
            Some((_, said)) => *said = says,
            None => told.by_view.push((view, says)),
        }
        let Some(told) = server.told.get(&*uri) else {
            continue;
        };
        let list = rendered(server, &uri, told);
        if list == told.published {
            continue;
        }
        send(server, &uri, 0, &list);
        if let Some(told) = server.told.get_mut(&*uri) {
            told.published = list;
        }
    }
}

/// Tells the editor what is wrong with each file it is owed the
/// diagnostics of, in the order of their URIs: gopls's
/// `diagnoseChangedViews` for a session without views.
///
/// Without a view, nothing is wrong with a file but that no view holds
/// it, which gopls says of an open file whose name ends in `.go` and
/// whose package clause has a name. So the diagnostics of a file
/// change only with the file, and every change to a file marks it:
/// the files that are owed are all there is to send.
pub fn publish<W: Write>(server: &mut Server<W>) {
    server.session.seek_open();
    for uri in mem::take(&mut server.owed) {
        let open = server.session.overlay(&uri);
        let version = open.map_or(0, Overlay::version);
        let named = open
            .filter(|_| uri.ends_with(".go"))
            .and_then(Overlay::package_name);
        let mut list = String::new();
        if let Some(range) = named {
            // The decoder has read the URI as that of a file.
            let path = protocol::path_of(&uri).unwrap_or_default();
            write_orphan(&mut list, &path, range);
        }
        send(server, &uri, version, &list);
    }
}
