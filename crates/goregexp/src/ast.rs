//! The syntax tree a pattern parses to.

use crate::class::Class;

/// A zero-width condition on the position between two characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assertion {
    /// `^` in multi-line mode: the start of the text or just after `\n`.
    BeginLine,
    /// `$` in multi-line mode: the end of the text or just before `\n`.
    EndLine,
    /// `\A`, and `^` outside multi-line mode.
    BeginText,
    /// `\z`, and `$` outside multi-line mode.
    EndText,
    /// `\b`.
    WordBoundary,
    /// `\B`.
    NotWordBoundary,
}

/// How many times a sub-expression may repeat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The fewest repetitions.
    pub min: u32,
    /// The most repetitions, or `None` for no limit.
    pub max: Option<u32>,
    /// Whether more repetitions are preferred over fewer.
    pub greedy: bool,
}

/// One node of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// Matches the empty string.
    Empty,
    /// One character in a set. A literal is a set of one, or of its case
    /// variants under `(?i)`.
    Class(Class),
    /// A zero-width assertion.
    Assert(Assertion),
    /// A capturing group. Group 0, the whole match, is not in the tree.
    Capture(u32, Box<Self>),
    /// A repeated sub-expression.
    Repeat(Bounds, Box<Self>),
    /// Sub-expressions one after another.
    Concat(Vec<Self>),
    /// Alternatives, the leftmost preferred.
    Alternate(Vec<Self>),
}
