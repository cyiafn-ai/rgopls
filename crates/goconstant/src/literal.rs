//! The value of a literal: Go's `MakeFromLiteral`.

use gobig::{Float, Int, Rat};
use gosyntax::literal::{unquote_bytes, unquote_char};
use gosyntax::token::Token;

use crate::misuse::Misuse;
use crate::value::{
    ROUNDING, Value, fraction, make_complex, make_float, make_int, make_int64, make_string,
    make_unknown, small_float,
};

/// The value of the Go literal `literal`, whose token is `kind`: an
/// integer, a float, an imaginary number, a rune or a string. A literal
/// that is not one of its kind has the unknown value.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `kind` is not the token of a literal.
pub fn make_from_literal(literal: &[u8], kind: Token) -> Result<Value, Misuse> {
    let value = if kind == Token::Int {
        let small = decimal(literal).map(make_int64);
        small.or_else(|| number(literal).and_then(Int::parse).map(make_int))
    } else if kind == Token::Float {
        number(literal).and_then(float)
    } else if kind == Token::Imag {
        let real = number(literal).and_then(|text| text.strip_suffix('i'));
        real.and_then(float)
            .map(|im| make_complex(make_int64(0), im))
    } else if kind == Token::Char {
        rune(literal)
    } else if kind == Token::String {
        unquote_bytes(literal).ok().map(|bytes| make_string(&bytes))
    } else {
        return Err(Misuse::Undefined);
    };
    Ok(value.unwrap_or_else(make_unknown))
}

/// The value of a decimal literal of at most 18 digits, which is most
/// integer literals of a program and needs no number of any size. Go
/// has the same shortcut, through `strconv.ParseInt`.
fn decimal(literal: &[u8]) -> Option<i64> {
    let plain = literal.len() <= 18
        && matches!(literal, [b'1'..=b'9', ..] | [b'0'])
        && literal.iter().all(u8::is_ascii_digit);
    plain.then(|| {
        let digit = |value, &byte: &u8| value * 10 + i64::from(byte - b'0');
        literal.iter().fold(0, digit)
    })
}

/// The text of a number, which is ASCII where it is a number at all.
fn number(literal: &[u8]) -> Option<&str> {
    str::from_utf8(literal).ok()
}

/// The value of a float literal: Go's `makeFloatFromLiteral`. It is a
/// fraction where the float is near enough to one for that.
fn float(literal: &str) -> Option<Value> {
    let value = Float::parse(literal, ROUNDING)?;
    if small_float(&value) {
        // A literal such as 6e-1886451601 is zero as a float and would
        // take forever to read as a fraction (golang.org/issue/20228).
        let literal = if value.sign() == 0 { "0" } else { literal };
        if let Some(exact) = Rat::parse(literal) {
            return Some(fraction(exact));
        }
    }
    Some(make_float(value))
}

/// The value of a rune literal: the first character or escape between
/// its two ends, whatever follows it, as in Go.
fn rune(literal: &[u8]) -> Option<Value> {
    let inside = literal.get(1..literal.len().checked_sub(1)?)?;
    let code = unquote_char(inside, b'\'').ok()?;
    Some(make_int64(i64::from(code)))
}
