//! `textDocument/formatting`: gopls's `internal/server/format.go`, with
//! `golang.Format`, `mod.Format` and `work.Format`.

use std::io::Write;

use gomodfile::{File as ModFile, ParseErrors, WorkFile};
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Mapper;

use super::diagnose::path;
use super::diagnostics::write_range;
use super::lookup::{self, Read};
use super::server::Server;
use crate::golang::File;
use crate::kind::Kind;
use crate::settings::Flag;

/// What rgopls answers where gopls would run gofumpt after gofmt.
const GOFUMPT: &str = "rgopls: formatting with gofumpt is not built yet";

/// The edits that format the file that `params` name, as JSON: a Go
/// file as gofmt prints it, a `go.mod` or `go.work` file as Go's
/// `modfile` prints it. A file of any other kind is `null`.
///
/// # Errors
///
/// When the session has no view for the file, the file cannot be read
/// or parsed, or gofumpt is asked for.
pub fn edits<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let uri = params.and_then(|params| params.at(&["textDocument", "uri"]));
    let uri = uri.map_or("", Value::text);
    let place = lookup::asked(server, uri)?;
    let fail = |error: String| ResponseError::new(0, error);
    match lookup::kind_of(server, place, uri) {
        Some(Kind::Go) => {
            let gofumpt = server
                .views
                .get(place)
                .is_some_and(|view| view.folder.settings.flag(Flag::GOFUMPT));
            match lookup::parse_go(server, uri, |file| go(file, gofumpt)) {
                Read::Go(answer) => answer.map_err(fail),
                Read::Other(_) => Ok(String::new()),
                Read::Unread(error) => Err(fail(error)),
            }
        }
        Some(kind @ (Kind::Mod | Kind::Work)) => {
            let text = server.session.text(uri).map_err(fail)?;
            let formatted =
                module(kind, &path(uri), &text).map_err(|errors| fail(errors.to_string()))?;
            written(&Mapper::new(&text), &text, &formatted).map_err(fail)
        }
        _ => Ok(String::new()),
    }
}

/// The edits that format the Go file `file`. A file with a syntax error
/// is formatted from the text it was given, where gofmt may still find
/// a list of declarations, and its edits are those of the text that
/// gopls repaired, as gopls does.
fn go(file: &File<'_>, gofumpt: bool) -> Result<String, String> {
    if !file.broken() && gofumpt {
        return Err(GOFUMPT.to_owned());
    }
    let formatted = gofmt::source(file.given()).map_err(|error| error.to_string())?;
    written(&file.mapper(), file.src(), &formatted)
}

/// The text of the `go.mod` or `go.work` file at `path` as Go's
/// `modfile` prints it after parsing `text`.
fn module(kind: Kind, path: &str, text: &[u8]) -> Result<Vec<u8>, ParseErrors> {
    let syntax = if kind == Kind::Work {
        WorkFile::parse(path, text)?.syntax
    } else {
        ModFile::parse(path, text)?.syntax
    };
    Ok(gomodfile::format(&syntax))
}

/// The edits that turn `before`, which `mapper` maps, into `after`, as
/// the JSON of gopls's `[]protocol.TextEdit`: `[]` when there are none.
///
/// # Errors
///
/// gopls's, for an edit that ends past the text: Go counts a byte that
/// is not UTF-8 as three.
fn written(mapper: &Mapper<'_>, before: &[u8], after: &[u8]) -> Result<String, String> {
    let edits = godiff::diff(before, after);
    // An edit is about 80 bytes and its new text.
    let mut out =
        String::with_capacity(edits.iter().map(|edit| 80 + edit.new.len()).sum::<usize>() + 2);
    out.push('[');
    for (at, edit) in edits.iter().enumerate() {
        let range = mapper
            .offset_range(edit.start, edit.end)
            .map_err(|error| error.to_string())?;
        if at > 0 {
            out.push(',');
        }
        out.push_str("{\"range\":");
        write_range(&mut out, range);
        out.push_str(",\"newText\":");
        json::write_str(&mut out, &edit.new);
        out.push('}');
    }
    out.push(']');
    Ok(out)
}
