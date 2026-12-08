//! Positions, ranges and locations.

/// A place in a document: a line and a count of UTF-16 code units into it,
/// both from 0. The order is the order of the text, as gopls's
/// `ComparePosition`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The line.
    pub line: u32,
    /// The UTF-16 code units before the place on its line.
    pub character: u32,
}

/// The text from `start` up to `end`. The order is by start, then by end,
/// as gopls's `CompareRange`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Range {
    /// Where the range starts.
    pub start: Position,
    /// Where it ends, which is not part of it.
    pub end: Position,
}

/// A range of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Location {
    /// The document, as a `file://` URI.
    pub uri: String,
    /// The range.
    pub range: Range,
}
