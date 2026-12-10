//! A Go file as the answers read it: gopls's `parsego.File`.

use gosyntax::ast::{Pos, Tree};
use gosyntax::parser::{Mode, Parsed, parse_file};
use gosyntax::scanner::line_column;
use protocol::{Lines, MapError, Mapper, Position, Range};

/// A Go file: its text, its tree, and the places of the text as an
/// editor names them.
#[derive(Debug)]
pub struct File<'src> {
    /// The text.
    src: &'src [u8],
    /// The tree, the syntax errors and the scanner's tables.
    parsed: Parsed,
    mapper: Mapper<'src>,
}

impl<'src> File<'src> {
    /// Parses `src` as gopls parses a file for an answer: in the mode
    /// of its `parsego.Full`, without Go's `SkipObjectResolution`,
    /// which the parser here has no need of.
    #[must_use]
    pub fn parse(src: &'src [u8]) -> Self {
        Self::mapped(src, Mapper::new(src))
    }

    /// [`Self::parse`] for a text whose line starts are known: an
    /// open file, of which the server keeps them.
    #[must_use]
    pub fn with_lines(src: &'src [u8], lines: &'src Lines) -> Self {
        Self::mapped(src, Mapper::with_lines(src, lines))
    }

    /// The file of `src` with `mapper` for its places.
    fn mapped(src: &'src [u8], mapper: Mapper<'src>) -> Self {
        let parsed = parse_file(src, Mode::ALL_ERRORS | Mode::PARSE_COMMENTS);
        Self {
            src,
            parsed,
            mapper,
        }
    }

    /// The text.
    #[must_use]
    pub const fn src(&self) -> &'src [u8] {
        self.src
    }

    /// The tree. It is not what Go's parser makes where the file is
    /// [`broken`](Self::broken): gopls mends the tree of such a file,
    /// and nothing here does that yet.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.parsed.tree
    }

    /// Whether the file has a syntax error.
    #[must_use]
    pub const fn broken(&self) -> bool {
        !self.parsed.errors.is_empty()
    }

    /// The line of `pos` from 1: gopls's `safetoken.Line`, which
    /// counts the lines of the text and reads no `//line` comment.
    #[must_use]
    pub fn line(&self, pos: Pos) -> usize {
        let offset = u32::try_from(pos.offset()).unwrap_or(u32::MAX);
        let line = line_column(&self.parsed.lines, offset).line;
        usize::try_from(line)
            .unwrap_or(usize::MAX)
            .saturating_add(1)
    }

    /// Where line `line` starts, counted from 1: Go's
    /// `File.LineStart`. Go panics for a line the file does not have,
    /// and here there is no answer.
    #[must_use]
    pub fn line_start(&self, line: usize) -> Option<Pos> {
        let start = self.parsed.lines.get(line.checked_sub(1)?)?;
        Some(Pos::at(*start))
    }

    /// The range from `start` up to `end` as an editor names it, or
    /// nothing where gopls's `PosRange` fails: a position that is not
    /// in the file, or an end before the start.
    #[must_use]
    pub fn range(&self, start: Pos, end: Pos) -> Option<Range> {
        let (start, end) = (self.offset(start)?, self.offset(end)?);
        self.mapper.offset_range(start, end).ok()
    }

    /// The offset of the place an editor names `position`: gopls's
    /// `Mapper.PositionOffset`.
    ///
    /// # Errors
    ///
    /// gopls's, when the file has no such place.
    pub fn offset_of(&self, position: Position) -> Result<usize, MapError> {
        self.mapper.position_offset(position)
    }

    /// The offset of `pos`: gopls's `safetoken.Offset`, which takes a
    /// position one byte past the end of the file for the end.
    fn offset(&self, pos: Pos) -> Option<usize> {
        let (offset, len) = (pos.offset(), self.src.len());
        if !pos.is_valid() || offset > len + 1 {
            return None;
        }
        Some(offset.min(len))
    }
}
