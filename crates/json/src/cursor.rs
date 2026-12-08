//! The reading position in the input, and the pieces of syntax that the
//! parser and the scanner both read.

use std::borrow::Cow;

use crate::fault::{Context, Kind, Rune, SyntaxError};
use crate::parse::MAX_DEPTH;
use crate::string;

/// A position in the input, and the pieces of syntax read from there.
///
/// It is for readers that decode a text piece by piece, as Go's
/// `encoding/json` does, and reports every error with Go's offset.
#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    /// The whole input.
    pub input: &'a [u8],
    /// How many bytes of it are read.
    pub pos: usize,
}

impl<'a> Cursor<'a> {
    /// A cursor at the start of `input`.
    #[must_use]
    pub const fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }

    /// Skips white space and returns the byte it stops at, without reading it.
    pub fn peek_after_space(&mut self) -> Option<u8> {
        let rest = self.input.get(self.pos..)?;
        let space = rest
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
            .count();
        self.pos += space;
        rest.get(space).copied()
    }

    /// Reads the opening bracket of a container inside `depth` open ones, if
    /// that is not too deep, and the bracket `close` if it comes next.
    /// Returns whether the container is closed, which means empty.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn open(&mut self, depth: usize, close: u8) -> Result<bool, SyntaxError> {
        self.pos += 1;
        if depth >= MAX_DEPTH {
            let offset = self.pos;
            let kind = Kind::MaxDepth;
            return Err(SyntaxError { offset, kind });
        }
        let empty = self.peek_after_space() == Some(close);
        if empty {
            self.pos += 1;
        }
        Ok(empty)
    }

    /// Reads the byte after a container's value: `true` for `close`, `false`
    /// for a comma.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn separator(&mut self, close: u8, context: Context) -> Result<bool, SyntaxError> {
        let Some(byte) = self.peek_after_space() else {
            return Err(self.unexpected_end());
        };
        if byte != close && byte != b',' {
            return Err(self.invalid(context));
        }
        self.pos += 1;
        Ok(byte == close)
    }

    /// Reads an object key and the colon after it.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn key(&mut self) -> Result<Cow<'a, str>, SyntaxError> {
        self.begin_key()?;
        let key = self.string()?;
        self.colon()?;
        Ok(key)
    }

    /// Reads an object key and the colon after it, and forgets the key.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn skip_key(&mut self) -> Result<(), SyntaxError> {
        self.begin_key()?;
        self.skip_string()?;
        self.colon()
    }

    /// Checks that a key's opening quote comes next.
    fn begin_key(&mut self) -> Result<(), SyntaxError> {
        match self.peek_after_space() {
            Some(b'"') => Ok(()),
            Some(_) => Err(self.invalid(Context::BeginKey)),
            None => Err(self.unexpected_end()),
        }
    }

    /// Reads the colon after a key.
    fn colon(&mut self) -> Result<(), SyntaxError> {
        match self.peek_after_space() {
            Some(b':') => self.pos += 1,
            Some(_) => return Err(self.invalid(Context::AfterKey)),
            None => return Err(self.unexpected_end()),
        }
        Ok(())
    }

    /// Reads the string literal whose opening quote comes next.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn string(&mut self) -> Result<Cow<'a, str>, SyntaxError> {
        let rest = self.input.get(self.pos + 1..).unwrap_or_default();
        let decoded = string::decode(rest).map_err(|error| self.inside_string(&error))?;
        self.pos += 1 + decoded.consumed;
        Ok(decoded.text)
    }

    /// Reads the string literal whose opening quote comes next, and forgets
    /// what it says.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn skip_string(&mut self) -> Result<(), SyntaxError> {
        let rest = self.input.get(self.pos + 1..).unwrap_or_default();
        let consumed = string::skip(rest).map_err(|error| self.inside_string(&error))?;
        self.pos += 1 + consumed;
        Ok(())
    }

    /// An error found in the string literal that starts here, with its
    /// offset counted from the start of the input.
    const fn inside_string(&self, error: &SyntaxError) -> SyntaxError {
        SyntaxError {
            offset: self.pos + 1 + error.offset,
            kind: error.kind,
        }
    }

    /// Reads the rest of the literal `word`, whose first byte comes next.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn literal(&mut self, word: &'static str) -> Result<(), SyntaxError> {
        for expecting in word.bytes() {
            match self.input.get(self.pos) {
                Some(&byte) if byte == expecting => self.pos += 1,
                Some(_) => return Err(self.invalid(Context::Literal { word, expecting })),
                None => return Err(self.unexpected_end()),
            }
        }
        Ok(())
    }

    /// Reads the number literal that starts here and returns its text.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn number(&mut self) -> Result<&'a str, SyntaxError> {
        let start = self.pos;
        if self.input.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        if self.input.get(self.pos) == Some(&b'0') {
            self.pos += 1;
        } else {
            self.digits(start)?;
        }
        if self.input.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            self.digits(start)?;
        }
        if matches!(self.input.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.input.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits(start)?;
        }
        let text = self.input.get(start..self.pos).unwrap_or_default();
        // The bytes are ASCII digits, signs, a point and an exponent mark.
        Ok(str::from_utf8(text).unwrap_or_default())
    }

    /// Reads one or more digits of the number that began at `start`.
    fn digits(&mut self, start: usize) -> Result<(), SyntaxError> {
        match self.input.get(self.pos) {
            Some(b'0'..=b'9') => {}
            Some(_) => return Err(self.invalid(Context::Number)),
            None => {
                let kind = Kind::UnexpectedEnd;
                return Err(SyntaxError {
                    offset: start,
                    kind,
                });
            }
        }
        while matches!(self.input.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        Ok(())
    }

    /// Checks that only white space follows the value that was read.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for what stands there instead.
    pub fn end(&mut self) -> Result<(), SyntaxError> {
        let trailing = self.peek_after_space();
        trailing.map_or(Ok(()), |_| Err(self.invalid(Context::AfterTopLevel)))
    }

    /// The error for the unread character at the current position.
    #[must_use]
    pub fn invalid(&self, context: Context) -> SyntaxError {
        let rest = self.input.get(self.pos..).unwrap_or_default();
        let what = Rune::first(rest);
        SyntaxError {
            offset: self.pos + what.len(),
            kind: Kind::InvalidCharacter { what, context },
        }
    }

    /// The error for an input that ends inside a value.
    #[must_use]
    pub const fn unexpected_end(&self) -> SyntaxError {
        SyntaxError {
            offset: self.input.len(),
            kind: Kind::UnexpectedEnd,
        }
    }
}
