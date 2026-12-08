//! The character reader under the scanner: one character of lookahead, the
//! line-start table, and the error list.
//!
//! It reports what `go/scanner`'s `next` reports, at the same moment: a NUL
//! byte, invalid UTF-8 and a misplaced byte order mark are errors as soon as
//! the character becomes the current one.

use super::{Error, classes};
use crate::unicode;

/// The byte order mark, which is legal only as the first character.
pub const BYTE_ORDER_MARK: char = '\u{feff}';

/// The largest source the scanner reads, so that every offset fits in `u32`.
const MAX_SOURCE: usize = 0xFFFF_FFFF;

/// Reads characters from the source and keeps the per-file tables.
#[derive(Debug)]
pub struct Cursor<'src> {
    /// The source, cut to [`MAX_SOURCE`] bytes.
    src: &'src [u8],
    /// The current character, or `None` at the end of the source.
    ch: Option<char>,
    /// The offset of the current character.
    offset: usize,
    /// The offset just after the current character.
    read_offset: usize,
    /// The offset at which the current line starts.
    line_start: usize,
    /// The offset of each line start read so far.
    lines: Vec<u32>,
    /// The errors so far, sorted by position.
    errors: Vec<Error>,
}

impl<'src> Cursor<'src> {
    /// A cursor on the first character of `src`, past a leading byte order
    /// mark.
    pub fn new(src: &'src [u8]) -> Self {
        let mut cursor = Self {
            src: src.get(..MAX_SOURCE).unwrap_or(src),
            ch: Some(' '),
            offset: 0,
            read_offset: 0,
            line_start: 0,
            lines: vec![0],
            errors: Vec::new(),
        };
        cursor.next();
        if cursor.ch == Some(BYTE_ORDER_MARK) {
            cursor.next();
        }
        cursor
    }

    /// The current character, or `None` at the end of the source.
    pub const fn ch(&self) -> Option<char> {
        self.ch
    }

    /// The offset of the current character.
    pub const fn offset(&self) -> usize {
        self.offset
    }

    /// Whether `offset` is where the current line starts.
    pub const fn at_line_start(&self, offset: usize) -> bool {
        offset == self.line_start
    }

    /// The byte after the current character, or 0 at the end of the source.
    pub fn peek(&self) -> u8 {
        self.src.get(self.read_offset).copied().unwrap_or(0)
    }

    /// The source.
    pub const fn source(&self) -> &'src [u8] {
        self.src
    }

    /// The source from `start` up to the current character.
    pub fn text_from(&self, start: usize) -> &'src [u8] {
        self.src.get(start..self.offset).unwrap_or_default()
    }

    /// The offset of each line start read so far.
    pub fn lines(&self) -> &[u32] {
        &self.lines
    }

    /// The errors so far, sorted by position.
    pub fn errors(&self) -> &[Error] {
        &self.errors
    }

    /// The line-start table and the errors, with their spare capacity
    /// returned.
    pub fn into_tables(self) -> (Vec<u32>, Vec<Error>) {
        let mut lines = self.lines;
        lines.shrink_to_fit();
        (lines, self.errors)
    }

    /// Records an error at `offset`. Errors stay sorted by position; errors
    /// at one position keep the order in which they were found.
    pub fn error<M: Into<String>>(&mut self, offset: usize, message: M) {
        let pos = position(offset);
        let index = self.errors.partition_point(|error| error.pos <= pos);
        let message = message.into();
        self.errors.insert(index, Error { pos, message });
    }

    /// Makes the next character the current one.
    pub fn next(&mut self) {
        let Some(&byte) = self.src.get(self.read_offset) else {
            self.offset = self.src.len();
            self.ch = None;
            return;
        };
        self.offset = self.read_offset;
        if self.ch == Some('\n') {
            self.line_start = self.offset;
            self.lines.push(position(self.offset));
        }
        if byte.is_ascii() && byte != 0 {
            self.read_offset += 1;
            self.ch = Some(char::from(byte));
        } else {
            self.read_special(byte);
        }
    }

    /// Reads a NUL byte or a character outside ASCII at `read_offset`, the
    /// two kinds that can be errors in themselves.
    fn read_special(&mut self, byte: u8) {
        let rest = self.src.get(self.read_offset..).unwrap_or_default();
        let (ch, width) = unicode::decode_first(rest).unwrap_or(('\0', 1));
        if byte == 0 {
            self.error(self.offset, "illegal character NUL");
        } else if ch == char::REPLACEMENT_CHARACTER && width == 1 {
            let utf16 = rest.starts_with(&[0xFF, 0xFE]) || rest.starts_with(&[0xFE, 0xFF]);
            if self.offset == 0 && utf16 {
                // A file in UTF-16 would be an error at every character, so
                // the rest of it is consumed here.
                self.error(self.offset, "illegal UTF-8 encoding (got UTF-16)");
                self.read_offset = self.src.len();
                self.ch = Some(ch);
                return;
            }
            self.error(self.offset, "illegal UTF-8 encoding");
        } else if ch == BYTE_ORDER_MARK && self.offset > 0 {
            self.error(self.offset, "illegal byte order mark");
        }
        self.read_offset += width;
        self.ch = Some(ch);
    }

    /// Moves past the current character and then past every byte in one of
    /// the classes of `mask`.
    ///
    /// The current character must not be a newline, and `mask` must hold only
    /// classes without newline: the bytes run over are then plain ASCII that
    /// needs no decoding, no error and no line bookkeeping.
    pub fn skip_while(&mut self, mask: u8) {
        let rest = self.src.get(self.read_offset..).unwrap_or_default();
        let run = rest
            .iter()
            .position(|&byte| classes::of(byte) & mask == 0)
            .unwrap_or(rest.len());
        self.read_offset += run;
        self.next();
    }
}

/// `offset` as a position. No offset exceeds [`MAX_SOURCE`], so the
/// conversion never saturates.
pub fn position(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
}
