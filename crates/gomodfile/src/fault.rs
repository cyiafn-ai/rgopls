//! The errors a file that cannot be read is reported with.

use std::fmt;

use crate::tree::Position;

/// One thing wrong with a file, and where, as Go's `modfile.Error`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    filename: Box<str>,
    /// The message, after the verb and module path that Go puts before
    /// some messages, with their colon and space.
    text: Box<str>,
    /// How many bytes of `text` are that verb and path.
    directive: u32,
    line: u32,
    rune: u32,
    byte: u32,
}

/// A number of a position as the error stores it. A file is under 4 GiB.
fn narrow(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

impl ParseError {
    /// The error `message` at `pos` of the file `filename`.
    pub(crate) fn new(filename: &str, pos: Position, message: &str) -> Self {
        Self {
            filename: filename.into(),
            text: message.into(),
            directive: 0,
            line: narrow(pos.line),
            rune: narrow(pos.rune),
            byte: narrow(pos.byte),
        }
    }

    /// This error with `directive` before its message.
    pub(crate) fn about(mut self, directive: &str) -> Self {
        self.text = [directive, self.message()].concat().into();
        self.directive = narrow(directive.len());
        self
    }

    /// The name the file was parsed under.
    #[must_use]
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Where the parser found the fault: the start of the line for a
    /// directive, and the exact place for a fault of syntax. All zeros
    /// when there is no place.
    #[must_use]
    pub fn pos(&self) -> Position {
        let wide = |value| usize::try_from(value).unwrap_or(usize::MAX);
        Position {
            line: wide(self.line),
            rune: wide(self.rune),
            byte: wide(self.byte),
        }
    }

    /// What is wrong, in Go's words: the text of the `Err` of Go's error,
    /// which is what gopls shows. A byte of the file that is not UTF-8
    /// shows as U+FFFD, as it does when gopls sends the message.
    #[must_use]
    pub fn message(&self) -> &str {
        let directive = usize::try_from(self.directive).unwrap_or(usize::MAX);
        self.text.get(directive..).unwrap_or_default()
    }
}

impl fmt::Display for ParseError {
    /// Writes the error as Go does: the column only when it is past the
    /// start of the line, and no position at all when the line is unknown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            filename,
            text,
            line,
            rune,
            ..
        } = self;
        if *rune > 1 {
            write!(f, "{filename}:{line}:{rune}: ")?;
        } else if *line > 0 {
            write!(f, "{filename}:{line}: ")?;
        } else if !filename.is_empty() {
            write!(f, "{filename}: ")?;
        }
        f.write_str(text)
    }
}

impl std::error::Error for ParseError {}

/// Everything wrong with the directives of a file, in the order of the
/// file, as Go's `modfile.ErrorList`. A fault of syntax is alone in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseErrors {
    list: Vec<ParseError>,
}

impl ParseErrors {
    /// The errors of `list`, which has at least one.
    pub(crate) const fn new(list: Vec<ParseError>) -> Self {
        Self { list }
    }

    /// The errors, in the order of the file.
    #[must_use]
    pub fn list(&self) -> &[ParseError] {
        &self.list
    }
}

impl From<ParseError> for ParseErrors {
    fn from(error: ParseError) -> Self {
        Self::new(vec![error])
    }
}

impl fmt::Display for ParseErrors {
    /// Writes the errors one to a line, as Go does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.list.iter().enumerate() {
            if index > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{error}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ParseErrors {}
