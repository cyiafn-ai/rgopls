//! `textDocument/documentSymbol`: gopls's `internal/server/symbols.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;

use super::client::Level;
use super::diagnostics::write_range;
use super::lookup::{self, Read};
use super::options::Ability;
use super::server::Server;
use crate::golang::symbols::{Kind as SymbolKind, Symbol, Symbols, symbols};
use crate::kind::Kind;
use protocol::Range;

/// What rgopls answers for a template file with an action, whose
/// symbols gopls reads with its own parser of templates. A template
/// without one has no symbols.
const TEMPLATE: &str = "rgopls: document symbols of template files are not built yet";

/// The symbols of the file that `params` name, as JSON: a tree of
/// `DocumentSymbol` for an editor that shows one, else a list of
/// `SymbolInformation` for the symbols of the declarations alone. A
/// file that is no Go file has none, which is `null`. A file that
/// cannot be read has none either, and the error is logged.
///
/// # Errors
///
/// When the session has no view for the file.
pub fn symbols_of<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let tree = server.options.can(Ability::HierarchicalSymbols);
    let uri = params.and_then(|params| params.at(&["textDocument", "uri"]));
    let asked = uri.map_or("", Value::text);
    let uri = protocol::parse_document_uri(asked).map_or_else(|_| asked.to_owned(), Into::into);
    let written = |found: &Symbols| {
        if tree {
            nested(found)
        } else {
            flat(found, &uri)
        }
    };
    match lookup::read_go(server, params, |file| written(&symbols(file)))? {
        Read::Go(answer) => Ok(answer),
        Read::Other(Some(Kind::Tmpl)) => match server.session.text(asked) {
            Ok(text) if text.windows(2).any(|pair| pair == b"{{") => {
                Err(ResponseError::new(0, TEMPLATE.to_owned()))
            }
            Ok(_) => Ok("[]".to_owned()),
            Err(error) => Ok(failed(server, &error)),
        },
        Read::Other(_) => Ok(String::new()),
        Read::Unread(error) => {
            let error = format!("getting file for DocumentSymbols: {error}");
            Ok(failed(server, &error))
        }
    }
}

/// The answer `null`, after gopls's log of `error`.
fn failed<W: Write + Send>(server: &Server<W>, error: &str) -> String {
    server
        .link
        .log(Level::Error, &format!("DocumentSymbols failed: {error}"));
    String::new()
}

/// A `SymbolInformation` in gopls's order of members: `location` in
/// `uri` at `range`, the name and kind of `symbol`, and
/// `containerName` unless it is empty.
pub(super) fn information(
    out: &mut String,
    uri: &str,
    range: Range,
    symbol: (&str, SymbolKind),
    container: &str,
) {
    out.push_str("{\"location\":{\"uri\":");
    json::write_str(out, uri);
    out.push_str(",\"range\":");
    write_range(out, range);
    out.push_str("},\"name\":");
    json::write_str(out, symbol.0);
    out.push_str(",\"kind\":");
    json::write_int(out, i64::from(symbol.1.number()));
    if !container.is_empty() {
        out.push_str(",\"containerName\":");
        json::write_str(out, container);
    }
    out.push('}');
}

/// The name, detail, kind and ranges of `symbol` as the start of the
/// JSON of gopls's `protocol.DocumentSymbol`, without its closing brace.
fn head(out: &mut String, symbol: &Symbol) {
    out.push_str("{\"name\":");
    json::write_str(out, &symbol.name);
    if !symbol.detail.is_empty() {
        out.push_str(",\"detail\":");
        json::write_str(out, &symbol.detail);
    }
    out.push_str(",\"kind\":");
    json::write_int(out, i64::from(symbol.kind.number()));
    out.push_str(",\"range\":");
    write_range(out, symbol.range.unwrap_or_default());
    out.push_str(",\"selectionRange\":");
    write_range(out, symbol.selection.unwrap_or_default());
}

/// A list of symbols being written, and the index of the next one.
type Open<'a> = (&'a [usize], usize);

/// `found` as the JSON of gopls's `[]protocol.DocumentSymbol`, children
/// inside their parents. It is written in a loop: a tree of symbols can
/// be deeper than a stack allows.
fn nested(found: &Symbols) -> String {
    let mut out = String::from("[");
    let mut open: Vec<Open<'_>> = vec![(&found.top, 0)];
    while let Some((list, next)) = open.last_mut() {
        let Some(&at) = list.get(*next) else {
            out.push(']');
            open.pop();
            if !open.is_empty() {
                out.push('}');
            }
            continue;
        };
        if *next > 0 {
            out.push(',');
        }
        *next += 1;
        let Some(symbol) = found.all.get(at) else {
            continue;
        };
        head(&mut out, symbol);
        if symbol.children.is_empty() {
            out.push('}');
        } else {
            out.push_str(",\"children\":[");
            open.push((&symbol.children, 0));
        }
    }
    out
}

/// The symbols of the declarations in `found` as the JSON of gopls's
/// `[]protocol.SymbolInformation`, each placed by its range in the file
/// `uri`.
fn flat(found: &Symbols, uri: &str) -> String {
    let mut out = String::from("[");
    for (at, symbol) in found
        .top
        .iter()
        .filter_map(|&at| found.all.get(at))
        .enumerate()
    {
        if at > 0 {
            out.push(',');
        }
        information(
            &mut out,
            uri,
            symbol.range.unwrap_or_default(),
            (&symbol.name, symbol.kind),
            "",
        );
    }
    out.push(']');
    out
}
