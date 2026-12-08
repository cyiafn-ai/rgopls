//! Conversion between byte offsets and positions: gopls's
//! `protocol.Mapper`.

use std::error::Error;
use std::fmt;

use crate::place::{Position, Range};

/// Why an offset or a position has no counterpart in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// The offset is past the end of the file.
    Offset {
        /// The offset.
        offset: usize,
        /// The length of the file.
        len: usize,
    },
    /// The start offset of a range is past the end of the file.
    RangeStart {
        /// The offset.
        offset: usize,
        /// The length of the file.
        len: usize,
    },
    /// The end offset of a range is past the end of the file.
    RangeEnd {
        /// The offset.
        offset: usize,
        /// The length of the file.
        len: usize,
    },
    /// The start offset of a range is after its end offset.
    OffsetsReversed {
        /// The start.
        start: usize,
        /// The end.
        end: usize,
    },
    /// The start position of a range is after its end position.
    PositionsReversed {
        /// The offset of the start.
        start: usize,
        /// The offset of the end.
        end: usize,
    },
    /// The file has fewer lines.
    Line {
        /// The line of the position.
        line: u32,
        /// How many lines the file has.
        lines: usize,
    },
    /// The position is on the line after the last, or further on its line
    /// than the file goes.
    PastEndOfFile,
    /// The position is further on its line than the line goes.
    PastEndOfLine,
    /// A byte before the position on its line is not UTF-8.
    InvalidUtf8,
}

impl fmt::Display for MapError {
    /// Writes the error in gopls's words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Offset { offset, len } => write!(f, "invalid offset {offset} (want 0-{len})"),
            Self::RangeStart { offset, len } => {
                write!(f, "start: invalid offset {offset} (want 0-{len})")
            }
            Self::RangeEnd { offset, len } => {
                write!(f, "end: invalid offset {offset} (want 0-{len})")
            }
            Self::OffsetsReversed { start, end } => {
                write!(f, "start offset ({start}) > end ({end})")
            }
            Self::PositionsReversed { start, end } => {
                write!(f, "start (offset {start}) > end (offset {end})")
            }
            Self::Line { line, lines } => {
                write!(f, "line number {line} out of range 0-{lines}")
            }
            Self::PastEndOfFile => f.write_str("column is beyond end of file"),
            Self::PastEndOfLine => f.write_str("column is beyond end of line"),
            Self::InvalidUtf8 => f.write_str("buffer contains invalid UTF-8 text"),
        }
    }
}

impl Error for MapError {}

/// The line an offset is on.
struct Line {
    /// The line, from 0.
    number: usize,
    /// The offset of its first byte.
    start: usize,
    /// Whether the offset is at the end of the line, between the `\r` and
    /// the `\n` of a CRLF line end. Such an offset is reported one byte
    /// earlier, before the `\r`.
    after_cr: bool,
}

/// A file's bytes and where its lines start, for converting between byte
/// offsets and positions.
///
/// Building one reads the file once. A conversion allocates nothing: an
/// offset finds its line by binary search, and only the text of that line
/// is read to count UTF-16 code units.
#[derive(Clone, Debug)]
pub struct Mapper<'a> {
    content: &'a [u8],
    /// The offset of the first byte of each line. The first is 0, and the
    /// text after the last `\n` is a line even when it is empty.
    line_starts: Vec<u32>,
    /// Whether any byte is outside ASCII. If none is, a column is a byte
    /// count.
    non_ascii: bool,
}

impl<'a> Mapper<'a> {
    /// The mapper of a file with the bytes `content`.
    ///
    /// Offsets are `u32` in the table, so lines that start past the first
    /// 4 GiB are not found.
    #[must_use]
    pub fn new(content: &'a [u8]) -> Self {
        let mut line_starts = vec![0];
        let mut non_ascii = false;
        for (offset, &byte) in content.iter().enumerate() {
            if byte == b'\n' {
                line_starts.push(u32::try_from(offset + 1).unwrap_or(u32::MAX));
            } else if !byte.is_ascii() {
                non_ascii = true;
            }
        }
        Self {
            content,
            line_starts,
            non_ascii,
        }
    }

    /// The bytes of the file.
    #[must_use]
    pub const fn content(&self) -> &'a [u8] {
        self.content
    }

    /// The position of the byte offset `offset`.
    ///
    /// # Errors
    ///
    /// [`MapError::Offset`] when the offset is past the end of the file.
    pub fn offset_position(&self, offset: usize) -> Result<Position, MapError> {
        let len = self.content.len();
        if offset > len {
            return Err(MapError::Offset { offset, len });
        }
        let line = self.line(offset);
        let text = self.content.get(line.start..offset).unwrap_or_default();
        let units = if self.non_ascii {
            utf16_len(text)
        } else {
            text.len()
        };
        Ok(Position {
            line: narrow(line.number),
            character: narrow(units - usize::from(line.after_cr)),
        })
    }

    /// The range of the bytes from `start` up to `end`.
    ///
    /// # Errors
    ///
    /// When `start` is after `end`, or either is past the end of the file.
    pub fn offset_range(&self, start: usize, end: usize) -> Result<Range, MapError> {
        if start > end {
            return Err(MapError::OffsetsReversed { start, end });
        }
        let len = self.content.len();
        let from = self
            .offset_position(start)
            .or(Err(MapError::RangeStart { offset: start, len }))?;
        let to = self
            .offset_position(end)
            .or(Err(MapError::RangeEnd { offset: end, len }))?;
        Ok(Range {
            start: from,
            end: to,
        })
    }

    /// The line and the column of `offset` as a person counts them: both
    /// from 1, the column in bytes.
    #[must_use]
    pub fn offset_line_col8(&self, offset: usize) -> (usize, usize) {
        let line = self.line(offset);
        let column = offset.saturating_sub(line.start) + 1 - usize::from(line.after_cr);
        (line.number + 1, column)
    }

    /// The byte offset of `position`. A position in the middle of a
    /// character that takes two UTF-16 code units is at the start of that
    /// character.
    ///
    /// # Errors
    ///
    /// When the file has no such line, the line is shorter, or the text
    /// before the position on its line is not UTF-8.
    pub fn position_offset(&self, position: Position) -> Result<usize, MapError> {
        let lines = self.line_starts.len();
        let line = usize::try_from(position.line).unwrap_or(usize::MAX);
        if line > lines {
            return Err(MapError::Line {
                line: position.line,
                lines,
            });
        }
        let Some(&start) = self.line_starts.get(line) else {
            if position.character == 0 {
                return Ok(self.content.len());
            }
            return Err(MapError::PastEndOfFile);
        };
        let start = widen(start);
        let rest = self.content.get(start..).unwrap_or_default();
        Ok(start + column_bytes(rest, position.character)?)
    }

    /// The byte offsets of the start and the end of `range`.
    ///
    /// # Errors
    ///
    /// When either position has no offset, or the start is after the end.
    pub fn range_offsets(&self, range: Range) -> Result<(usize, usize), MapError> {
        let start = self.position_offset(range.start)?;
        let end = self.position_offset(range.end)?;
        if start > end {
            return Err(MapError::PositionsReversed { start, end });
        }
        Ok((start, end))
    }

    /// The line that holds `offset`.
    fn line(&self, offset: usize) -> Line {
        let next = self
            .line_starts
            .partition_point(|&start| widen(start) <= offset);
        let end_of_line = self
            .line_starts
            .get(next)
            .map_or(self.content.len(), |&start| widen(start) - 1);
        let before = offset.checked_sub(1).and_then(|at| self.content.get(at));
        let number = next.saturating_sub(1);
        Line {
            number,
            start: self.line_starts.get(number).copied().map_or(0, widen),
            after_cr: offset == end_of_line && before == Some(&b'\r'),
        }
    }
}

/// How many bytes of `line`, the text from the start of a line on, come
/// before the UTF-16 code unit number `character`.
fn column_bytes(line: &[u8], character: u32) -> Result<usize, MapError> {
    let mut bytes = 0;
    let mut units = 0;
    while units < character {
        let rest = line.get(bytes..).unwrap_or_default();
        let Some((ch, size)) = gounicode::decode_first(rest) else {
            return Err(MapError::PastEndOfFile);
        };
        if ch == '\n' {
            return Err(MapError::PastEndOfLine);
        }
        if size == 1 && ch == char::REPLACEMENT_CHARACTER {
            return Err(MapError::InvalidUtf8);
        }
        units += narrow(ch.len_utf16());
        if units > character {
            // The position is between the two code units of `ch`.
            break;
        }
        bytes += size;
    }
    Ok(bytes)
}

/// How many UTF-16 code units `text` takes, as gopls's `UTF16Len`: a byte
/// that is not part of a valid encoding counts as one.
fn utf16_len(text: &[u8]) -> usize {
    text.utf8_chunks()
        .map(|chunk| {
            let valid: usize = chunk.valid().chars().map(char::len_utf16).sum();
            valid + chunk.invalid().len()
        })
        .sum()
}

/// A table offset as an index.
fn widen(offset: u32) -> usize {
    usize::try_from(offset).unwrap_or(usize::MAX)
}

/// A count as a protocol number.
fn narrow(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
