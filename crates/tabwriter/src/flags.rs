//! The flags of a tab writer.

use std::ops::BitOr;

/// How a writer treats its text: a set of the flags below, joined with
/// `|`. The flags have the values of Go's `tabwriter` constants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flags(u8);

impl Flags {
    /// No flag.
    pub const NONE: Self = Self(0);
    /// Pass HTML tags through with no width, and count an entity such as
    /// `&lt;` as one character.
    pub const FILTER_HTML: Self = Self(1);
    /// Drop the escape bytes around escaped text instead of passing them
    /// through.
    pub const STRIP_ESCAPE: Self = Self(2);
    /// Right-align the text of a cell.
    pub const ALIGN_RIGHT: Self = Self(4);
    /// Give no width to a column whose cells are all empty and end in
    /// vertical tabs.
    pub const DISCARD_EMPTY_COLUMNS: Self = Self(8);
    /// Fill the empty cells at the start of a line with tabs, whatever
    /// the padding byte is.
    pub const TAB_INDENT: Self = Self(16);
    /// Write a `|` between columns and a line of dashes where a form feed
    /// ends them.
    pub const DEBUG: Self = Self(32);

    /// Whether `flag` is set.
    #[must_use]
    pub const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }

    /// These flags without `flag`.
    #[must_use]
    pub const fn without(self, flag: Self) -> Self {
        Self(self.0 & !flag.0)
    }

    /// The flags that the bits of a Go flag word name. Other bits are
    /// dropped.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 63)
    }
}

impl BitOr for Flags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}
