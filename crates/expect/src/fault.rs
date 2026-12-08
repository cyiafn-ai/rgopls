//! The error a file whose notes cannot be read is reported with.

use std::error::Error;
use std::fmt;

/// Why the notes of a file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The byte of the file the message is about, when it is about one.
    pub offset: Option<usize>,
    /// What is wrong.
    pub message: Box<str>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ParseError {}
