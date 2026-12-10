//! `textDocument/selectionRange`: gopls's
//! `internal/server/selection_range.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::diagnostics::write_range;
use super::lookup::{self, Read};
use super::server::Server;
use super::sync;
use crate::golang::File;
use crate::golang::selection::{self, Unranged};
use crate::kind::Kind;

/// What rgopls answers for a file whose text gopls changes ten times and
/// then logs.
const STUCK: &str =
    "rgopls: selection ranges in a file that gopls changes ten times are not built yet";

/// What rgopls answers where a node of a mended tree has no range. gopls
/// then answers with positions of its own file set, which differ from
/// run to run.
const UNPLACED: &str = "rgopls: a node of the mended tree has no place in the file";

/// The selection ranges of each position that `params` name in their
/// file, as JSON: for each, the range of the innermost node there with
/// the ranges of the nodes around it as its parents.
///
/// # Errors
///
/// When the session has no view for the file, the file is no Go file
/// or cannot be read, or a position is not in the file: gopls's words
/// for the first that fails.
pub fn ranges<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let positions = params.and_then(|params| params.field("positions"));
    let positions = positions.into_iter().flat_map(Value::items);
    let answer = |file: &File<'_>| {
        if file.stuck() {
            return Err(ResponseError::new(0, STUCK.to_owned()));
        }
        let paths = positions.map(|at| selection::ranges(file, sync::position(Some(at))));
        match paths.collect::<Result<Vec<_>, _>>() {
            Ok(paths) => Ok(written(&paths)),
            Err(Unranged::Position(error)) => Err(ResponseError::new(0, error.to_string())),
            Err(Unranged::Node) => Err(ResponseError::new(0, UNPLACED.to_owned())),
        }
    };
    match lookup::read_go(server, params, answer)? {
        Read::Go(answer) => answer,
        Read::Other(kind) => {
            let name = Kind::name(kind);
            let text = format!("SelectionRange not supported for file of type {name}");
            Err(ResponseError::new(0, text))
        }
        Read::Unread(error) => Err(ResponseError::new(0, error)),
    }
}

/// `paths` as the JSON of gopls's `[]protocol.SelectionRange`: each
/// range with the next one out as its `parent`.
fn written(paths: &[Vec<Range>]) -> String {
    let mut out = String::from("[");
    for (at, path) in paths.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        for (step, range) in path.iter().enumerate() {
            out.push_str(if step == 0 {
                "{\"range\":"
            } else {
                ",\"parent\":{\"range\":"
            });
            write_range(&mut out, *range);
        }
        out.extend(path.iter().map(|_| '}'));
    }
    out.push(']');
    out
}
