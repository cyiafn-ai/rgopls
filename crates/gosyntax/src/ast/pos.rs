//! Positions in a source file.

/// A position in a source file, or no position.
///
/// It is `go/token`'s `Pos` for a file whose base is 1: the byte offset plus
/// one, with zero for no position. Four bytes hold it, and comparing two
/// positions compares where they are in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos(u32);

impl Pos {
    /// No position, Go's `token.NoPos`. It sorts before every position.
    pub const NONE: Self = Self(0);

    /// The position of the byte at `offset`.
    #[must_use]
    pub const fn at(offset: u32) -> Self {
        Self(offset.saturating_add(1))
    }

    /// Whether this is a position in the file.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// The byte offset. No position has the offset 0.
    #[must_use]
    pub fn offset(self) -> usize {
        usize::try_from(self.0.saturating_sub(1)).unwrap_or(usize::MAX)
    }

    /// The position `bytes` after this one, Go's `pos + bytes`.
    #[must_use]
    pub const fn plus(self, bytes: u32) -> Self {
        Self(self.0.saturating_add(bytes))
    }

    /// The position `bytes` before this one.
    #[must_use]
    pub const fn minus(self, bytes: u32) -> Self {
        Self(self.0.saturating_sub(bytes))
    }
}
