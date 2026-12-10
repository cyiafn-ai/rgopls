//! `textDocument/foldingRange`: gopls's
//! `internal/server/folding_range.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;

use super::lookup::{self, Read};
use super::options::Ability;
use super::server::Server;
use crate::golang::folding::{self, Fold, Kind as Held};

/// The folding ranges of the file that `params` name, as JSON: a list,
/// or nothing, which is `null`, for a file that is no Go file, has a
/// syntax error or folds nothing. gopls never answers an empty list.
///
/// # Errors
///
/// When the session has no view for the file, and Go's error when the
/// file is not open and cannot be read.
pub fn ranges<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let line_only = server.options.can(Ability::LineFoldingOnly);
    match lookup::read_go(server, params, |file| folding::ranges(file, line_only))? {
        Read::Go(folds) => Ok(written(&folds)),
        Read::Other(_) => Ok(String::new()),
        Read::Unread(error) => Err(ResponseError::new(0, error)),
    }
}

/// `folds` as the JSON of gopls's `[]protocol.FoldingRange`.
fn written(folds: &[Fold]) -> String {
    // A range is at most 80 bytes with small numbers.
    let mut out = String::with_capacity(folds.len() * 80);
    for (at, fold) in folds.iter().enumerate() {
        out.push(if at == 0 { '[' } else { ',' });
        let (start, end) = (fold.range.start, fold.range.end);
        let numbers = [
            (r#"{"startLine":"#, start.line),
            (r#","startCharacter":"#, start.character),
            (r#","endLine":"#, end.line),
            (r#","endCharacter":"#, end.character),
        ];
        for (name, number) in numbers {
            out.push_str(name);
            json::write_int(&mut out, i64::from(number));
        }
        out.push_str(match fold.kind {
            Held::Region => "}",
            Held::Comment => r#","kind":"comment"}"#,
            Held::Imports => r#","kind":"imports"}"#,
        });
    }
    if !folds.is_empty() {
        out.push(']');
    }
    out
}
