//! One table for every expression of a tree: which slot each one has.

use super::{ExprId, Tree};

/// The most kinds that a tagged id tells apart.
const KINDS: usize = 32;

/// The slot of each expression of one tree in a table that has one slot
/// for every expression.
///
/// What a pass learns about an expression, such as its type, can then
/// be kept in a `Vec` instead of a map: the expressions of each kind are
/// in a row, in the order of their arena.
#[derive(Clone, Copy, Debug)]
pub struct Slots {
    /// The slot of the first expression of each kind.
    starts: [u32; KINDS],
    /// How many slots there are.
    len: u32,
}

impl Slots {
    /// The slots of the expressions of `tree`.
    #[must_use]
    pub fn of(tree: &Tree) -> Self {
        let mut starts = [0; KINDS];
        let mut len = 0_u32;
        for (start, count) in starts.iter_mut().zip(ExprId::counts(tree)) {
            *start = len;
            len = len.saturating_add(u32::try_from(count).unwrap_or(u32::MAX));
        }
        Self { starts, len }
    }

    /// The slot of the expression `x` of the tree.
    #[must_use]
    pub fn at(&self, x: ExprId) -> usize {
        let start = self.starts.get(x.tag()).copied().unwrap_or(0);
        usize::try_from(start)
            .unwrap_or(usize::MAX)
            .saturating_add(x.index())
    }

    /// How many slots there are: one for each expression of the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        usize::try_from(self.len).unwrap_or(usize::MAX)
    }

    /// Whether the tree has no expression.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}
