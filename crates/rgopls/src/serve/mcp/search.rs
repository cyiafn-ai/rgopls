//! The tool `go_search`: gopls's `internal/mcp/search.go`.

use std::io::Write;

use json::Value;

use crate::golang::symbols::Kind;
use crate::serve::server::Server;
use crate::serve::wsymbol;

/// The symbols of the workspace that the argument `query` matches, as
/// the workspace symbols of the editor find them, one a line with its
/// kind and its file.
///
/// # Errors
///
/// An empty query, and the failure of the search.
pub fn search<W: Write + Send>(
    server: &mut Server<W>,
    arguments: &Value<'_>,
) -> Result<String, String> {
    let query = arguments.get("query").and_then(Value::as_str);
    let query = query.unwrap_or_default();
    if query.is_empty() {
        return Err("empty query".to_owned());
    }
    let matched = wsymbol::matched(server, query)
        .map_err(|error| format!("failed to execute symbol query: {}", error.message))?;
    if matched.is_empty() {
        return Ok("No symbols found.".to_owned());
    }
    let mut out = "Top symbol matches:\n".to_owned();
    for symbol in matched {
        let kind = if symbol.kind == Kind::Class {
            "Type".into()
        } else {
            protocol::symbol_kind(i64::from(symbol.kind.number()))
        };
        let path = protocol::path_of(&symbol.uri).unwrap_or_default();
        for part in ["\t", &symbol.name, " (", &kind, " in `", &path, "`)\n"] {
            out.push_str(part);
        }
    }
    Ok(out)
}
