//! Rune, string and raw string literals, with the validation of their
//! escape sequences.

use super::cursor::Cursor;
use super::{classes, unicode_notation};
use crate::token::Token;

/// The largest value a `\x` or octal escape can give.
const MAX_BYTE: u32 = 0xFF;

/// Scans an interpreted string literal that starts at `start`. Its opening
/// quote is consumed.
pub fn string(cursor: &mut Cursor<'_>, start: usize) -> Token {
    loop {
        match cursor.ch() {
            None | Some('\n') => {
                cursor.error(start, "string literal not terminated");
                break;
            }
            Some('"') => {
                cursor.next();
                break;
            }
            Some('\\') => {
                cursor.next();
                escape(cursor, '"');
            }
            Some(_) => cursor.skip_while(classes::STRING),
        }
    }
    Token::String
}

/// Scans a raw string literal that starts at `start`. Its opening backquote
/// is consumed.
pub fn raw_string(cursor: &mut Cursor<'_>, start: usize) -> Token {
    loop {
        match cursor.ch() {
            None => {
                cursor.error(start, "raw string literal not terminated");
                break;
            }
            Some('`') => {
                cursor.next();
                break;
            }
            Some('\n') => cursor.next(),
            Some(_) => cursor.skip_while(classes::RAW_STRING),
        }
    }
    Token::String
}

/// Scans a rune literal that starts at `start`. Its opening quote is
/// consumed.
pub fn rune(cursor: &mut Cursor<'_>, start: usize) -> Token {
    let mut valid = true;
    let mut characters = 0;
    loop {
        let ch = cursor.ch();
        if matches!(ch, None | Some('\n')) {
            // An escape error is enough; the missing quote follows from it.
            if valid {
                cursor.error(start, "rune literal not terminated");
                valid = false;
            }
            break;
        }
        cursor.next();
        if ch == Some('\'') {
            break;
        }
        characters += 1;
        // After a bad escape, scanning continues to the closing quote.
        if ch == Some('\\') && !escape(cursor, '\'') {
            valid = false;
        }
    }
    if valid && characters != 1 {
        cursor.error(start, "illegal rune literal");
    }
    Token::Char
}

/// Scans an escape sequence after its backslash, where `quote` is the quote
/// that may be escaped. On a syntax error it stops at the offending character
/// and reports `false`.
fn escape(cursor: &mut Cursor<'_>, quote: char) -> bool {
    let start = cursor.offset();
    let (count, base, max) = match cursor.ch() {
        Some(ch) if ch == quote || "abfnrtv\\".contains(ch) => {
            cursor.next();
            return true;
        }
        Some('0'..='7') => (3, 8, MAX_BYTE),
        Some('x') => (2, 16, MAX_BYTE),
        Some('u') => (4, 16, u32::from(char::MAX)),
        Some('U') => (8, 16, u32::from(char::MAX)),
        Some(_) => {
            cursor.error(start, "unknown escape sequence");
            return false;
        }
        None => {
            cursor.error(start, "escape sequence not terminated");
            return false;
        }
    };
    if base == 16 {
        cursor.next();
    }
    let Some(value) = escape_digits(cursor, count, base) else {
        return false;
    };
    let valid = value <= max && char::from_u32(value).is_some();
    if !valid {
        cursor.error(start, "escape sequence is invalid Unicode code point");
    }
    valid
}

/// Scans the `count` digits of an escape sequence and returns their value,
/// or reports the character that is not a digit of `base`.
fn escape_digits(cursor: &mut Cursor<'_>, count: u32, base: u32) -> Option<u32> {
    let mut value: u32 = 0;
    for _ in 0..count {
        let ch = cursor.ch();
        let digit = ch.and_then(|ch| ch.to_digit(base));
        let Some(digit) = digit else {
            let message = ch.map_or_else(
                || "escape sequence not terminated".to_owned(),
                |ch| {
                    let ch = unicode_notation(ch);
                    format!("illegal character {ch} in escape sequence")
                },
            );
            cursor.error(cursor.offset(), message);
            return None;
        };
        value = value.wrapping_mul(base).wrapping_add(digit);
        cursor.next();
    }
    Some(value)
}
