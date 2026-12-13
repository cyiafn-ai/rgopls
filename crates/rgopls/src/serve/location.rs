//! Parts of files as an answer names them: gopls's
//! `protocol.Location`, for the requests that answer with places.

use jsonrpc::ResponseError;
use protocol::{Lines, Mapper, Range};

use super::diagnostics::write_range;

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
