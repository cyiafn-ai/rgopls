//! The parts of a number in text that are not its digits: the sign and
//! the exponent, as Go's `scanSign` and `scanExponent` read them, and a
//! floating-point literal taken apart with them.

use crate::nat;

/// A floating-point literal taken apart: its digits read as one whole
/// number, times a power of five and a power of two.
pub struct Literal {
    /// Whether the literal has a minus sign.
    pub negative: bool,
    /// The digits without the point, in the form of `nat`.
    pub digits: Vec<u64>,
    /// The power of five that scales the digits.
    pub five: i64,
    /// The power of two that scales them.
    pub two: i64,
}

/// Reads the whole of `text` as a literal of any base with an optional
/// sign and an optional exponent: what Go's `Rat.SetString` and
/// `Float.Parse` have in common.
pub fn literal(text: &str) -> Option<Literal> {
    let mut text = text.as_bytes();
    let negative = sign(&mut text)?;
    let mantissa = nat::text::scan(&mut text, true)?;
    let exponent = exponent(&mut text)?;
    if !text.is_empty() {
        return None;
    }
    // A digit after the point divides by the base once.
    let (mut five, mut two) = match mantissa.base {
        10 => (-mantissa.fraction, -mantissa.fraction),
        2 => (0, -mantissa.fraction),
        8 => (0, -mantissa.fraction * 3),
        _ => (0, -mantissa.fraction * 4),
    };
    if !exponent.binary {
        five = five.wrapping_add(exponent.value);
    }
    two = two.wrapping_add(exponent.value);
    Some(Literal {
        negative,
        digits: mantissa.value,
        five,
        two,
    })
}

/// Takes a sign off the start of `text` and says whether it is `-`.
/// Go reports an empty text as an error, which is `None` here.
pub fn sign(text: &mut &[u8]) -> Option<bool> {
    let (&first, rest) = text.split_first()?;
    if first == b'-' || first == b'+' {
        *text = rest;
    }
    Some(first == b'-')
}

/// An exponent read from text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exponent {
    /// The exponent itself.
    pub value: i64,
    /// Whether it is a power of two, after `p`, and not one of ten,
    /// after `e`.
    pub binary: bool,
}

/// Takes an exponent off the start of `text`: `e` or `p`, an optional
/// sign, and decimal digits that `_` may separate. Without one the
/// exponent is zero.
///
/// The result is `None` for what Go reports as an error: no digits, a
/// separator that does not separate two digits, or a value too large
/// for an `i64`.
pub fn exponent(text: &mut &[u8]) -> Option<Exponent> {
    let binary = match text.first() {
        Some(b'e' | b'E') => false,
        Some(b'p' | b'P') => true,
        _ => {
            return Some(Exponent {
                value: 0,
                binary: false,
            });
        }
    };
    *text = text.get(1..)?;
    let mut digits = String::new();
    if let Some((&sign @ (b'+' | b'-'), rest)) = text.split_first() {
        *text = rest;
        if sign == b'-' {
            digits.push('-');
        }
    }
    let mut after_digit = false;
    let mut misplaced = false;
    while let Some((&byte, rest)) = text.split_first() {
        if byte.is_ascii_digit() {
            digits.push(char::from(byte));
            after_digit = true;
        } else if byte == b'_' {
            misplaced |= !after_digit;
            after_digit = false;
        } else {
            break;
        }
        *text = rest;
    }
    // No digit is before the end: there is none, or a separator is last.
    if misplaced || !after_digit {
        return None;
    }
    let value = digits.parse().ok()?;
    Some(Exponent { value, binary })
}
