//! Replacing parts of a text: Go's `diff.Apply` and gopls's
//! `protocol.ApplyEdits`.

use std::error::Error;
use std::fmt;

use crate::mapper::{MapError, Mapper};
use crate::place::Range;

/// A replacement of the bytes from `start` up to `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit<'text> {
    /// The offset of the first byte replaced.
    pub start: usize,
    /// The offset after the last byte replaced.
    pub end: usize,
    /// What takes their place.
    pub new: &'text str,
}

/// A replacement of a range of a document, as the protocol sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEdit<'text> {
    /// The range replaced.
    pub range: Range,
    /// What takes its place.
    pub new_text: &'text str,
}

/// Why a list of edits cannot be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// An edit ends before it starts or reaches past the end of the text.
    OutOfBounds,
    /// Two edits replace the same byte.
    Overlapping,
    /// The range of an edit is not in the document.
    Range(MapError),
}

impl fmt::Display for EditError {
    /// Writes the error in Go's words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds => f.write_str("diff has out-of-bounds edits"),
            Self::Overlapping => f.write_str("diff has overlapping edits"),
            Self::Range(error) => error.fmt(f),
        }
    }
}

impl Error for EditError {}

/// `src` with every edit made. The edits may come in any order: they are
/// made in the order of the text, and edits at one place in the order
/// given.
///
/// # Errors
///
/// When an edit is outside `src` or two edits overlap.
pub fn apply(src: &[u8], edits: &[Edit<'_>]) -> Result<Vec<u8>, EditError> {
    let mut ordered: Vec<&Edit<'_>> = edits.iter().collect();
    ordered.sort_by_key(|edit| (edit.start, edit.end));
    let mut out = Vec::with_capacity(src.len());
    let mut last_end = 0;
    for edit in ordered {
        if edit.start > edit.end || edit.end > src.len() {
            return Err(EditError::OutOfBounds);
        }
        let kept = src.get(last_end..edit.start);
        out.extend_from_slice(kept.ok_or(EditError::Overlapping)?);
        out.extend_from_slice(edit.new.as_bytes());
        last_end = edit.end;
    }
    out.extend_from_slice(src.get(last_end..).unwrap_or_default());
    Ok(out)
}

/// The file of `mapper` with every edit of `edits` made, as gopls's
/// `protocol.ApplyEdits`.
///
/// # Errors
///
/// When a range is not in the file or two edits overlap.
pub fn apply_text_edits(mapper: &Mapper<'_>, edits: &[TextEdit<'_>]) -> Result<Vec<u8>, EditError> {
    let mut by_offset = Vec::with_capacity(edits.len());
    for edit in edits {
        let (start, end) = mapper.range_offsets(edit.range).map_err(EditError::Range)?;
        by_offset.push(Edit {
            start,
            end,
            new: edit.new_text,
        });
    }
    apply(mapper.content(), &by_offset)
}
