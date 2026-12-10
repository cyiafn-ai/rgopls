//! The positions of a text as gopls reads them with `safetoken` and Go's
//! `token.File`, for a file of base 1.

use gosyntax::ast::Pos;
use gosyntax::scanner::line_column;

/// A text and where its lines start.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    /// The bytes.
    pub src: &'a [u8],
    /// The offset at which each line starts.
    pub lines: &'a [u32],
}

impl Text<'_> {
    /// Go's `token.Pos` of `pos`: the offset plus one, or 0 for none.
    #[must_use]
    pub fn number(pos: Pos) -> i64 {
        if pos.is_valid() {
            i64::try_from(pos.offset()).unwrap_or(i64::MAX) + 1
        } else {
            0
        }
    }

    /// The position whose Go `token.Pos` is `number`.
    #[must_use]
    pub fn pos(number: i64) -> Pos {
        u32::try_from(number - 1).map_or(Pos::NONE, Pos::at)
    }

    /// Just past the last byte: Go's `File.End`.
    #[must_use]
    pub fn end(&self) -> i64 {
        i64::try_from(self.src.len()).unwrap_or(i64::MAX) + 1
    }

    /// The offset of `pos`, or nothing where gopls's `safetoken.Offset`
    /// fails: a position before the text or more than one byte past its
    /// end. The position one byte past the end, where Go's parser can end
    /// a bad expression, is the length of the text, as in gopls.
    #[must_use]
    pub fn offset(&self, pos: Pos) -> Option<usize> {
        let offset = usize::try_from(Self::number(pos) - 1).ok()?;
        let len = self.src.len();
        (offset <= len + 1).then_some(offset.min(len))
    }

    /// The offsets of `start` and `end`: gopls's `safetoken.Offsets`.
    #[must_use]
    pub fn offsets(&self, start: Pos, end: Pos) -> Option<(usize, usize)> {
        let (from, to) = (self.offset(start)?, self.offset(end)?);
        (start <= end).then_some((from, to))
    }

    /// The line of `pos` from 1: gopls's `safetoken.Line`.
    #[must_use]
    pub fn line(&self, pos: Pos) -> usize {
        if !pos.is_valid() {
            return 0;
        }
        let number = Self::number(pos).min(self.end());
        let offset = u32::try_from(number - 1).unwrap_or(0);
        let line = line_column(self.lines, offset).line;
        usize::try_from(line)
            .unwrap_or(usize::MAX)
            .saturating_add(1)
    }

    /// How many lines the text has: Go's `File.LineCount`.
    #[must_use]
    pub const fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Where line `line` starts, from 1: Go's `File.LineStart`, which
    /// panics where the text has no such line.
    #[must_use]
    pub fn line_start(&self, line: usize) -> Option<Pos> {
        let start = self.lines.get(line.checked_sub(1)?)?;
        Some(Pos::at(*start))
    }
}
