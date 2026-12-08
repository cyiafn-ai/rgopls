//! What is wrong with the files, as the editor is told with
//! `textDocument/publishDiagnostics`. gopls's
//! `internal/server/diagnostics.go`, of which only the files that no
//! view holds are built.

use std::io::Write;
use std::mem;

use protocol::{Position, Range};

use super::server::Server;
use super::session::Overlay;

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

/// Appends to `out` the one thing that is wrong with the Go file at
/// `path` that no view holds, said at `range`: gopls's
/// `OrphanedFileDiagnostics`.
fn write_orphan(out: &mut String, path: &str, range: Range) {
    out.push_str("{\"range\":{\"start\":");
    write_position(out, range.start);
    out.push_str(",\"end\":");
    write_position(out, range.end);
    out.push_str("},\"severity\":2,\"source\":\"go list\",\"message\":");
    let message = format!(
        "No active builds contain {path}: consider opening a new workspace folder containing it"
    );
    json::write_str(out, &message);
    out.push('}');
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
        // An editor that sends no version sends 0, and so does gopls
        // for a file that is not open: it leaves the 0 out.
        let version = open.map_or(0, Overlay::version);
        let named = open
            .filter(|_| uri.ends_with(".go"))
            .and_then(Overlay::package_name);
        let sent = server.link.conn.notify(PUBLISH, |out| {
            out.push_str("{\"uri\":");
            json::write_str(out, &uri);
            if version != 0 {
                out.push_str(",\"version\":");
                json::write_int(out, i64::from(version));
            }
            out.push_str(",\"diagnostics\":[");
            if let Some(range) = named {
                // The decoder has read the URI as that of a file.
                let path = protocol::path_of(&uri).unwrap_or_default();
                write_orphan(out, &path, range);
            }
            out.push_str("]}");
        });
        // gopls gives up the diagnosis when it cannot send, and
        // nothing more can be sent then anyway.
        drop(sent);
    }
}
