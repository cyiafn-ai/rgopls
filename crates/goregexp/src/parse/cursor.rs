//! Reading the pattern: a position in it, and the backslash escapes that
//! stand for one character.

use crate::class;
use crate::fault::{Code, SyntaxError};

const fn is_octal(byte: u8) -> bool {
    matches!(byte, b'0'..=b'7')
}

/// A position in a pattern.
pub struct Cursor<'p> {
    /// The whole pattern.
    pub pattern: &'p str,
    /// The byte offset of the next unread character.
    pub pos: usize,
}

impl<'p> Cursor<'p> {
    /// The unread part of the pattern.
    pub fn rest(&self) -> &'p str {
        self.pattern.get(self.pos..).unwrap_or_default()
    }

    /// The next byte, unread.
    pub fn peek(&self) -> Option<u8> {
        self.rest().bytes().next()
    }

    /// Reads one character.
    pub fn bump(&mut self) -> Option<char> {
        let ch = self.rest().chars().next()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    /// Reads `byte` if it is next.
    pub fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.pos += 1;
        }
        found
    }

    /// The error `code` about the text from `start` to the cursor.
    pub fn fail(&self, code: Code, start: usize) -> SyntaxError {
        let expr = self.pattern.get(start..self.pos).unwrap_or_default();
        SyntaxError::new(code, expr)
    }

    /// Reads a backslash escape that stands for one character and returns
    /// its code point.
    pub fn escape(&mut self) -> Result<u32, SyntaxError> {
        let start = self.pos;
        self.pos += 1;
        let Some(ch) = self.bump() else {
            return Err(SyntaxError::new(Code::TrailingBackslash, ""));
        };
        let code = match ch {
            // One digit alone would be a backreference, which Go lacks.
            '1'..='7' if !self.peek().is_some_and(is_octal) => None,
            '0'..='7' => Some(self.octal(ch)),
            'x' => self.hex(),
            'a' => Some(7),
            'f' => Some(12),
            'n' => Some(10),
            'r' => Some(13),
            't' => Some(9),
            'v' => Some(11),
            _ if ch.is_ascii() && !ch.is_ascii_alphanumeric() => Some(u32::from(ch)),
            _ => None,
        };
        code.ok_or_else(|| self.fail(Code::InvalidEscape, start))
    }

    /// Reads the rest of an octal escape of up to three digits, the first
    /// of which is `first`.
    fn octal(&mut self, first: char) -> u32 {
        let mut value = first.to_digit(8).unwrap_or(0);
        for _ in 0..2 {
            let Some(digit) = self.peek().filter(|&byte| is_octal(byte)) else {
                break;
            };
            value = value * 8 + u32::from(digit - b'0');
            self.pos += 1;
        }
        value
    }

    /// Reads what follows `\x`: two hexadecimal digits, or any number of
    /// them in braces.
    fn hex(&mut self) -> Option<u32> {
        let first = self.bump()?;
        if first != '{' {
            let second = self.bump();
            return Some(first.to_digit(16)? * 16 + second?.to_digit(16)?);
        }
        let mut value = 0;
        let mut digits = 0;
        loop {
            let ch = self.bump()?;
            if ch == '}' {
                break;
            }
            value = value * 16 + ch.to_digit(16)?;
            if value > class::MAX {
                return None;
            }
            digits += 1;
        }
        (digits > 0).then_some(value)
    }
}
