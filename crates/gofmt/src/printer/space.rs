//! The white space that the printer has not written yet.

use super::Printer;
use super::output::write_byte;

/// A piece of white space, or a change of the indentation, that the
/// printer holds back until the next token, so that comments can go
/// before, between or after them. Go's `whiteSpace`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// Nothing: a piece that was dropped.
    #[default]
    Ignore,
    Blank,
    /// A vertical tab: a cell boundary that the tab writer lines up and
    /// the trimmer turns into a tab.
    Vtab,
    Newline,
    /// A line break that also ends the alignment of the lines above.
    Formfeed,
    Indent,
    Unindent,
}

impl Space {
    /// The byte that the piece is written as.
    const fn byte(self) -> Option<u8> {
        match self {
            Self::Blank => Some(b' '),
            Self::Vtab => Some(0x0b),
            Self::Newline => Some(b'\n'),
            Self::Formfeed => Some(0x0c),
            Self::Ignore | Self::Indent | Self::Unindent => None,
        }
    }

    pub const fn is_linebreak(self) -> bool {
        matches!(self, Self::Newline | Self::Formfeed)
    }
}

/// Go's `wsbuf`, which holds 16 pieces. When a 17th comes, the printer
/// writes the 16 first, so a comment after that many pieces is placed
/// without them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pending {
    pieces: [Space; Self::CAPACITY],
    len: usize,
}

impl Pending {
    const CAPACITY: usize = 16;

    pub fn as_slice(&self) -> &[Space] {
        self.pieces.get(..self.len).unwrap_or_default()
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_full(&self) -> bool {
        self.len == Self::CAPACITY
    }

    pub fn get(&self, at: usize) -> Space {
        self.as_slice().get(at).copied().unwrap_or_default()
    }

    pub fn set(&mut self, at: usize, piece: Space) {
        if let Some(slot) = self.pieces.get_mut(at).filter(|_| at < self.len) {
            *slot = piece;
        }
    }

    pub fn push(&mut self, piece: Space) {
        if let Some(slot) = self.pieces.get_mut(self.len) {
            *slot = piece;
            self.len += 1;
        }
    }

    /// Makes `piece` the only one.
    pub fn replace(&mut self, piece: Space) {
        self.len = 0;
        self.push(piece);
    }

    /// Drops the first `count` pieces.
    fn drop_front(&mut self, count: usize) {
        let count = count.min(self.len);
        self.pieces.copy_within(count..self.len, 0);
        self.len -= count;
    }

    /// Go's `containsLinebreak`.
    pub fn has_linebreak(&self) -> bool {
        self.as_slice().iter().any(|piece| piece.is_linebreak())
    }
}

/// Go's `writeWhitespace`: writes the first `count` pending pieces.
pub fn write_whitespace(p: &mut Printer<'_>, count: usize) {
    let mut at = 0;
    while at < count {
        let piece = p.pending.get(at);
        // A line break before an unindent that corrects the indentation
        // for a label changes places with it, and ends the alignment, so
        // that a long label does not move the lines before it.
        if piece.is_linebreak() && at + 1 < count && p.pending.get(at + 1) == Space::Unindent {
            p.pending.set(at, Space::Unindent);
            p.pending.set(at + 1, Space::Formfeed);
            continue;
        }
        match piece {
            Space::Indent => p.indent += 1,
            Space::Unindent => p.indent = p.indent.saturating_sub(1),
            Space::Ignore | Space::Blank | Space::Vtab | Space::Newline | Space::Formfeed => {}
        }
        if let Some(byte) = piece.byte() {
            write_byte(p, byte, 1);
        }
        at += 1;
    }
    p.pending.drop_front(count);
}
