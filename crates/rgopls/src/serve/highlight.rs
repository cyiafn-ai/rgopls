//! `textDocument/documentHighlight`: gopls's
//! `internal/server/highlight.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;

use super::checking;
use super::client::Level;
use super::diagnostics::write_range;
use super::lookup::{self, Read};
use super::server::Server;
use crate::golang::File;
use crate::golang::highlight::{self, Highlight, Unlit};
use crate::kind::Kind;

/// What rgopls answers for an assembly file, whose highlights gopls
/// makes with its own reading of assembly.
const ASSEMBLY: &str = "rgopls: highlights in assembly files are not built yet";

/// What rgopls answers for a template file, whose highlights gopls
/// makes with its own parser of templates.
const TEMPLATE: &str = "rgopls: highlights in template files are not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: highlights in a file that gopls changes ten times are not built yet";

/// What rgopls answers where a node of a mended tree has no range.
/// gopls then logs positions of its own file set, which differ from
/// run to run.
const UNPLACED: &str = "rgopls: a node of the mended tree has no place in the file";

/// The highlights for the selection that `params` name in their
/// file, as JSON: every part of the file that goes with the
/// selection, in the order of the text. gopls writes them in the
/// order of a Go map. Without any the answer is `null`, also for a
/// file of a kind without highlights, and where gopls finds no
/// package or no place for the selection, which it logs.
///
/// # Errors
///
/// gopls's for a position outside the range and for a session
/// without a view for the file, and where highlights are not built:
/// in assembly and template files, and in a package whose types are
/// not checked here.
pub fn highlights<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let selection = lookup::selection(params)?;
    let uri = params.and_then(|params| params.at(&["textDocument", "uri"]));
    let uri = uri.map_or("", Value::text);
    let place = lookup::asked(server, uri)?;
    let unbuilt = |text: &str| Err(ResponseError::new(0, text.to_owned()));
    match lookup::kind_of(server, place, uri) {
        Some(Kind::Go) => {}
        Some(Kind::Asm) => return unbuilt(ASSEMBLY),
        Some(Kind::Tmpl) => return unbuilt(TEMPLATE),
        _ => return Ok(String::new()),
    }
    let clean = protocol::cleaned(uri).unwrap_or_default();
    let held = match checking::package_of(server, place, &clean)? {
        Ok(held) => held,
        Err(error) => {
            let error = format!("getting package for Highlight: {error}");
            return Ok(failed(server, &error));
        }
    };
    let found = server.views.get(place).zip(held.info());
    let Some((view, info)) = found else {
        return unbuilt(checking::UNCHECKED);
    };
    let answer = |file: &File<'_>| {
        let found = highlight::of(file, info, view.typed.store(), selection);
        (!file.stuck()).then_some(found)
    };
    match lookup::parse_go(server, uri, answer) {
        Read::Go(Some(Ok(found))) => Ok(written(&found)),
        Read::Go(Some(Err(Unlit::Position(error)))) => Ok(failed(server, &error.to_string())),
        Read::Go(Some(Err(Unlit::Node))) => unbuilt(UNPLACED),
        Read::Go(None) => unbuilt(STUCK),
        Read::Other(_) => Ok(String::new()),
        Read::Unread(error) => Err(ResponseError::new(0, error)),
    }
}

/// The answer `null`, after gopls's log of `error`.
fn failed<W: Write + Send>(server: &Server<W>, error: &str) -> String {
    let text = format!("no highlight: {error}");
    server.link.log(Level::Error, &text);
    String::new()
}

/// `found` as the JSON of gopls's `[]protocol.DocumentHighlight`,
/// which is `null` without any.
fn written(found: &[Highlight]) -> String {
    // One is at most 90 bytes with small numbers.
    let mut out = String::with_capacity(found.len() * 90);
    for (at, one) in found.iter().enumerate() {
        out.push_str(if at == 0 {
            "[{\"range\":"
        } else {
            ",{\"range\":"
        });
        write_range(&mut out, one.range);
        out.push_str(",\"kind\":");
        out.push(one.kind.digit());
        out.push('}');
    }
    if !found.is_empty() {
        out.push(']');
    }
    out
}
