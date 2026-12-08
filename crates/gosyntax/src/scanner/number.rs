//! Number literals: every form of the Go specification, with `go/scanner`'s
//! messages for the malformed ones.

use super::classes;
use super::cursor::Cursor;
use crate::token::Token;

/// How a number literal starts, which decides its base and its name in
/// messages.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Radix {
    /// No prefix.
    Decimal,
    /// A leading `0`, the old way to write an octal literal.
    LeadingZero,
    /// `0b`.
    Binary,
    /// `0o`.
    Octal,
    /// `0x`.
    Hexadecimal,
}

impl Radix {
    /// The number of digit values of this radix, and what messages call a
    /// literal of it.
    const fn base_and_name(self) -> (u32, &'static str) {
        match self {
            Self::Decimal => (10, "decimal literal"),
            Self::LeadingZero | Self::Octal => (8, "octal literal"),
            Self::Binary => (2, "binary literal"),
            Self::Hexadecimal => (16, "hexadecimal literal"),
        }
    }
}

/// What a run of digits and `_` separators held.
#[derive(Clone, Copy, Default)]
struct Seen {
    digit: bool,
    separator: bool,
}

/// The mantissa of a literal as scanned so far.
struct Mantissa {
    radix: Radix,
    seen: Seen,
    /// The offset of the first digit that is too large for the radix.
    invalid_digit: Option<usize>,
}

impl Mantissa {
    /// Scans a run of digits and separators into the mantissa. A radix of at
    /// most ten takes every decimal digit and records the first one that is
    /// out of range, so that `08` is one literal with an error.
    fn digits(&mut self, cursor: &mut Cursor<'_>) {
        let (base, _) = self.radix.base_and_name();
        let class = if base <= 10 {
            classes::DECIMAL
        } else {
            classes::HEX
        };
        while let Some(ch) = cursor.ch().filter(|&ch| is_digit_or_separator(ch, class)) {
            let out_of_range = ch.to_digit(16).is_some_and(|digit| digit >= base);
            if out_of_range && self.invalid_digit.is_none() {
                self.invalid_digit = Some(cursor.offset());
            }
            self.seen.separator |= ch == '_';
            self.seen.digit |= ch != '_';
            cursor.next();
        }
    }

    /// Scans the prefix and the digits before the radix point.
    fn integer_part(&mut self, cursor: &mut Cursor<'_>) {
        if cursor.ch() == Some('0') {
            cursor.next();
            self.radix = match cursor.ch() {
                Some('x' | 'X') => Radix::Hexadecimal,
                Some('o' | 'O') => Radix::Octal,
                Some('b' | 'B') => Radix::Binary,
                Some(_) | None => Radix::LeadingZero,
            };
            if self.radix == Radix::LeadingZero {
                self.seen.digit = true;
            } else {
                cursor.next();
            }
        }
        self.digits(cursor);
    }
}

/// Whether `ch` is `_` or a digit of `class`.
fn is_digit_or_separator(ch: char, class: u8) -> bool {
    ch == '_' || classes::is(Some(ch), class)
}

/// Scans the number literal at the current character, which is a decimal
/// digit, or a `.` before one.
pub fn scan(cursor: &mut Cursor<'_>) -> Token {
    let start = cursor.offset();
    let mut mantissa = Mantissa {
        radix: Radix::Decimal,
        seen: Seen::default(),
        invalid_digit: None,
    };
    let mut token = Token::Int;
    if cursor.ch() != Some('.') {
        mantissa.integer_part(cursor);
    }
    let (_, name) = mantissa.radix.base_and_name();
    if cursor.ch() == Some('.') {
        token = Token::Float;
        if matches!(mantissa.radix, Radix::Octal | Radix::Binary) {
            cursor.error(cursor.offset(), format!("invalid radix point in {name}"));
        }
        cursor.next();
        mantissa.digits(cursor);
    }
    if !mantissa.seen.digit {
        cursor.error(cursor.offset(), format!("{name} has no digits"));
    }
    let mut seen = mantissa.seen;
    if let Some(exponent) = exponent(cursor, mantissa.radix) {
        token = Token::Float;
        seen.separator |= exponent.separator;
    } else if mantissa.radix == Radix::Hexadecimal && token == Token::Float {
        let message = "hexadecimal mantissa requires a 'p' exponent";
        cursor.error(cursor.offset(), message);
    }
    if cursor.ch() == Some('i') {
        token = Token::Imag;
        cursor.next();
    }
    let text = cursor.text_from(start);
    let invalid_digit = mantissa.invalid_digit.filter(|_| token == Token::Int);
    if let Some(offset) = invalid_digit {
        let digit = text.get(offset - start).copied().map_or('0', char::from);
        cursor.error(offset, format!("invalid digit '{digit}' in {name}"));
    }
    if let Some(index) = invalid_separator(text).filter(|_| seen.separator) {
        cursor.error(start + index, "'_' must separate successive digits");
    }
    token
}

/// Scans an exponent, if one starts at the current character, and returns
/// what its digits held.
fn exponent(cursor: &mut Cursor<'_>, radix: Radix) -> Option<Seen> {
    let marker = cursor
        .ch()
        .filter(|ch| matches!(ch, 'e' | 'E' | 'p' | 'P'))?;
    let decimal = matches!(marker, 'e' | 'E');
    if decimal && !matches!(radix, Radix::Decimal | Radix::LeadingZero) {
        let message = format!("'{marker}' exponent requires decimal mantissa");
        cursor.error(cursor.offset(), message);
    } else if !decimal && radix != Radix::Hexadecimal {
        let message = format!("'{marker}' exponent requires hexadecimal mantissa");
        cursor.error(cursor.offset(), message);
    }
    cursor.next();
    if matches!(cursor.ch(), Some('+' | '-')) {
        cursor.next();
    }
    let mut digits = Mantissa {
        radix: Radix::Decimal,
        seen: Seen::default(),
        invalid_digit: None,
    };
    digits.digits(cursor);
    if !digits.seen.digit {
        cursor.error(cursor.offset(), "exponent has no digits");
    }
    Some(digits.seen)
}

/// What the previous byte of a literal was, for the separator rule.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Previous {
    /// A digit, or the base prefix, which counts as one.
    Digit,
    /// A `_`.
    Separator,
    /// Anything else, and the start of the literal.
    Other,
}

/// The index of the first `_` in the literal `text` that does not separate
/// two digits, if there is one.
fn invalid_separator(text: &[u8]) -> Option<usize> {
    let prefix = match text {
        [b'0', second, ..] => second.to_ascii_lowercase(),
        _ => b' ',
    };
    let prefixed = matches!(prefix, b'x' | b'o' | b'b');
    let mut previous = if prefixed {
        Previous::Digit
    } else {
        Previous::Other
    };
    for (index, &byte) in text.iter().enumerate().skip(if prefixed { 2 } else { 0 }) {
        let current = if byte == b'_' {
            Previous::Separator
        } else if byte.is_ascii_digit() || (prefix == b'x' && byte.is_ascii_hexdigit()) {
            Previous::Digit
        } else {
            Previous::Other
        };
        if current == Previous::Separator && previous != Previous::Digit {
            return Some(index);
        }
        if current == Previous::Other && previous == Previous::Separator {
            return Some(index - 1);
        }
        previous = current;
    }
    (previous == Previous::Separator).then(|| text.len() - 1)
}
