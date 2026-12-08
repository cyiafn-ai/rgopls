//! The error a file that cannot be read is reported with.

use std::fmt;

use crate::tree::Position;

/// Why a file could not be parsed, and where, as Go's `modfile.Error`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The name the file was parsed under.
    pub filename: Box<str>,
    /// Where the parser stopped.
    pub pos: Position,
    /// What is wrong, in Go's words.
    pub message: Box<str>,
}

impl fmt::Display for ParseError {
    /// Writes the error as Go does: the column only when it is past the
    /// start of the line, and no position at all when the line is unknown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            filename,
            pos,
            message,
        } = self;
        if pos.rune > 1 {
            write!(f, "{filename}:{}:{}: ", pos.line, pos.rune)?;
        } else if pos.line > 0 {
            write!(f, "{filename}:{}: ", pos.line)?;
        } else if !filename.is_empty() {
            write!(f, "{filename}: ")?;
        }
        f.write_str(message)
    }
}

impl std::error::Error for ParseError {}
