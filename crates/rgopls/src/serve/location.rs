//! Parts of files as an answer names them: gopls's
//! `protocol.Location`, for the requests that answer with places.

use gosyntax::ast::Pos;
use jsonrpc::ResponseError;
use protocol::{Lines, Mapper, Range};

use super::diagnostics::write_range;
use super::overlay::Overlay;
use super::server::Server;
use super::view::View;

/// A part of a file. Two are in gopls's order, `CompareLocation`: by
/// the URI, then by the range.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    pub uri: String,
    pub range: Range,
}

/// The error `text`, as the answer of a request.
pub fn failed<T, S: Into<String>>(text: S) -> Result<T, ResponseError<'static>> {
    Err(ResponseError::new(0, text.into()))
}

/// How an editor names the places of `text`, whose lines start as
/// `lines` says where that is known.
pub fn mapper<'a>(text: &'a [u8], lines: Option<&'a Lines>) -> Mapper<'a> {
    lines.map_or_else(
        || Mapper::new(text),
        |lines| Mapper::with_lines(text, lines),
    )
}

impl Location {
    /// The part from `start` up to `end` of the file `uri`, whose
    /// places `mapper` names: gopls's `Mapper.OffsetLocation`.
    ///
    /// # Errors
    ///
    /// gopls's for a part that is not in the text.
    pub fn of(
        uri: &str,
        mapper: &Mapper<'_>,
        start: usize,
        end: usize,
    ) -> Result<Self, ResponseError<'static>> {
        match mapper.offset_range(start, end) {
            Ok(range) => Ok(Self {
                uri: uri.to_owned(),
                range,
            }),
            Err(error) => failed(error.to_string()),
        }
    }
}

/// Where the name `len` bytes long at the position `pos` of the
/// types of `view` is: gopls's offset of the position in the text it
/// checked, counted in the text as it is given, and
/// `Mapper.OffsetLocation`. Nothing for a position that is in no
/// file, or whose name ends past the end of its file and one byte.
///
/// # Errors
///
/// Where the file cannot be read and the part is not in its text.
pub fn of_name<W>(
    server: &Server<W>,
    view: &View,
    pos: Pos,
    len: usize,
) -> Option<Result<Location, ResponseError<'static>>> {
    let placed = view.typed.place(pos)?;
    // gopls takes the position after the end of the file for the
    // end.
    let end = placed.offset + len;
    if end > placed.size + 1 {
        return None;
    }
    let uri = placed.uri.as_str();
    let file = match server.session.go_file(uri) {
        Ok(file) => file,
        Err(error) => return Some(failed(error)),
    };
    let lines = server.session.overlay(uri).map(Overlay::lines);
    let mapper = mapper(file.given(), lines);
    Some(Location::of(
        uri,
        &mapper,
        placed.offset,
        end.min(placed.size),
    ))
}

/// `found` as the JSON of gopls's `[]protocol.Location`, which is
/// nothing without any: Go writes `null` for a list that was never
/// made.
pub fn written(found: &[Location]) -> String {
    let mut out = String::new();
    for (at, one) in found.iter().enumerate() {
        out.push_str(if at == 0 { "[{\"uri\":" } else { ",{\"uri\":" });
        json::write_str(&mut out, &one.uri);
        out.push_str(",\"range\":");
        write_range(&mut out, one.range);
        out.push('}');
    }
    if !found.is_empty() {
        out.push(']');
    }
    out
}
