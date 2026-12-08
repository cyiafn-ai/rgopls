//! Unquoting: a port of `strconv.Unquote`.

use std::borrow::Cow;
use std::error::Error;
use std::fmt;

/// Why a literal could not be unquoted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnquoteError {
    /// The text is not a Go string or rune literal. This is `strconv`'s
    /// `ErrSyntax`.
    Syntax,
    /// The literal is valid, and byte escapes make its value something other
    /// than UTF-8, which only [`unquote_bytes`] can return.
    NotUtf8,
}

impl fmt::Display for UnquoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Syntax => "invalid syntax",
            Self::NotUtf8 => "value is not UTF-8",
        })
    }
}

impl Error for UnquoteError {}

/// The value of the Go literal `literal`: an interpreted string, a raw
/// string, or a rune literal, whose value is its one character.
///
/// The value borrows from `literal` when nothing in it needs decoding.
///
/// # Errors
///
/// [`UnquoteError::Syntax`] when `literal` is not exactly one literal, and
/// [`UnquoteError::NotUtf8`] when its value is not UTF-8.
pub fn unquote(literal: &str) -> Result<Cow<'_, str>, UnquoteError> {
    let Some(value) = decode(literal.as_bytes(), true)? else {
        let inner = literal.get(1..literal.len().saturating_sub(1));
        return inner.map(Cow::Borrowed).ok_or(UnquoteError::Syntax);
    };
    String::from_utf8(value)
        .map(Cow::Owned)
        .or(Err(UnquoteError::NotUtf8))
}

/// The value of the Go literal `literal`, as [`unquote`] gives it, for a
/// literal or a value that is not UTF-8.
///
/// A byte of `literal` that is not UTF-8 becomes U+FFFD in the value, as in
/// Go.
///
/// # Errors
///
/// [`UnquoteError::Syntax`] when `literal` is not exactly one literal.
pub fn unquote_bytes(literal: &[u8]) -> Result<Cow<'_, [u8]>, UnquoteError> {
    let Some(value) = decode(literal, false)? else {
        let inner = literal.get(1..literal.len().saturating_sub(1));
        return inner.map(Cow::Borrowed).ok_or(UnquoteError::Syntax);
    };
    Ok(Cow::Owned(value))
}

/// Decodes `literal`. `None` means that the value is the text between the
/// quotes, unchanged. `is_utf8` says that `literal` is known to be UTF-8.
fn decode(literal: &[u8], is_utf8: bool) -> Result<Option<Vec<u8>>, UnquoteError> {
    let (&quote, rest) = literal.split_first().ok_or(UnquoteError::Syntax)?;
    let close = rest.iter().position(|&byte| byte == quote);
    let (inner, after) = close
        .and_then(|close| rest.split_at_checked(close))
        .ok_or(UnquoteError::Syntax)?;
    let ends_at_quote = after.len() == 1;
    match quote {
        b'`' if !ends_at_quote => Err(UnquoteError::Syntax),
        b'`' if !inner.contains(&b'\r') => Ok(None),
        b'`' => Ok(Some(
            inner
                .iter()
                .copied()
                .filter(|&byte| byte != b'\r')
                .collect(),
        )),
        b'"' | b'\'' => {
            let escaped = inner.contains(&b'\\') || inner.contains(&b'\n');
            if escaped || !is_plain(quote, inner, is_utf8) {
                decode_escaped(quote, rest).map(Some)
            } else if ends_at_quote {
                Ok(None)
            } else {
                Err(UnquoteError::Syntax)
            }
        }
        _ => Err(UnquoteError::Syntax),
    }
}

/// Whether `inner`, which holds no backslash, is its own value between
/// `quote`s: UTF-8 for a string, one character for a rune literal.
fn is_plain(quote: u8, inner: &[u8], is_utf8: bool) -> bool {
    if quote == b'"' {
        return is_utf8 || str::from_utf8(inner).is_ok();
    }
    // `strconv` takes the empty rune literal for plain as well.
    gounicode::decode_first(inner).is_none_or(|(ch, width)| {
        width == inner.len() && (ch != char::REPLACEMENT_CHARACTER || width != 1)
    })
}

/// Decodes a string or rune literal one character or escape at a time.
/// `rest` is the literal after its opening `quote`.
fn decode_escaped(quote: u8, rest: &[u8]) -> Result<Vec<u8>, UnquoteError> {
    let mut value = Vec::with_capacity(rest.len());
    let mut input = rest;
    while let Some(&first) = input.first()
        && first != quote
    {
        unquote_char(&mut input, quote, &mut value)?;
        if first == b'\n' {
            return Err(UnquoteError::Syntax);
        }
        if quote == b'\'' {
            break;
        }
    }
    if input == [quote] {
        Ok(value)
    } else {
        Err(UnquoteError::Syntax)
    }
}

/// Decodes the character or escape sequence at the start of `input`, appends
/// what it stands for to `value`, and moves `input` past it. This is
/// `strconv.UnquoteChar`.
///
/// An ASCII character, a `\x` escape and an octal escape stand for one byte.
/// Every other character and escape stands for a character, stored as UTF-8.
fn unquote_char(input: &mut &[u8], quote: u8, value: &mut Vec<u8>) -> Result<(), UnquoteError> {
    let (&first, tail) = input.split_first().ok_or(UnquoteError::Syntax)?;
    if first.is_ascii() && first != b'\\' {
        *input = tail;
        value.push(first);
        return Ok(());
    }
    if !first.is_ascii() {
        let (ch, width) = gounicode::decode_first(input).ok_or(UnquoteError::Syntax)?;
        *input = input.get(width..).unwrap_or_default();
        push_char(value, ch);
        return Ok(());
    }
    let (&escape, tail) = tail.split_first().ok_or(UnquoteError::Syntax)?;
    *input = tail;
    let byte = match escape {
        b'a' => 0x07,
        b'b' => 0x08,
        b'f' => 0x0C,
        b'n' => b'\n',
        b'r' => b'\r',
        b't' => b'\t',
        b'v' => 0x0B,
        b'\\' => b'\\',
        b'\'' | b'"' if escape == quote => escape,
        b'x' => byte(digits(input, 2, 16)?)?,
        b'0'..=b'7' => {
            // One digit is read; two more follow.
            let high = u32::from(escape - b'0') << 6;
            byte(high | digits(input, 2, 8)?)?
        }
        b'u' | b'U' => {
            let count = if escape == b'u' { 4 } else { 8 };
            let ch = char::from_u32(digits(input, count, 16)?).ok_or(UnquoteError::Syntax)?;
            push_char(value, ch);
            return Ok(());
        }
        _ => return Err(UnquoteError::Syntax),
    };
    value.push(byte);
    Ok(())
}

/// Appends `ch` to `value` as UTF-8.
fn push_char(value: &mut Vec<u8>, ch: char) {
    value.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
}

/// The value of the `count` digits of base `radix` at the start of `input`,
/// which moves past them.
fn digits(input: &mut &[u8], count: usize, radix: u32) -> Result<u32, UnquoteError> {
    let (digits, tail) = input.split_at_checked(count).ok_or(UnquoteError::Syntax)?;
    *input = tail;
    digits
        .iter()
        .try_fold(0_u32, |value, &digit| {
            let digit = char::from(digit).to_digit(radix)?;
            Some(value.wrapping_mul(radix) | digit)
        })
        .ok_or(UnquoteError::Syntax)
}

/// The byte a `\x` or octal escape of `value` stands for, if it is one.
fn byte(value: u32) -> Result<u8, UnquoteError> {
    u8::try_from(value).or(Err(UnquoteError::Syntax))
}

/// The boolean that `text` spells, as `strconv.ParseBool` reads it: `1`,
/// `t` and `true` in three spellings, and their opposites.
#[must_use]
pub fn parse_bool(text: &str) -> Option<bool> {
    match text {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Some(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}
