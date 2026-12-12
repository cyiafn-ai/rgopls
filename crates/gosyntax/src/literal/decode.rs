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

/// A literal at the start of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefix<'a> {
    /// The value of the literal.
    pub value: Cow<'a, [u8]>,
    /// How many bytes of the text the literal is.
    pub len: usize,
}

/// The Go literal at the start of `text`: `strconv.QuotedPrefix` and
/// `Unquote` in one.
///
/// # Errors
///
/// [`UnquoteError::Syntax`] when `text` does not start with a literal.
pub fn unquote_prefix(text: &[u8]) -> Result<Prefix<'_>, UnquoteError> {
    let Decoded { value, len } = decode_prefix(text, false)?;
    let between_quotes = || text.get(1..len.saturating_sub(1)).unwrap_or_default();
    let value = value.map_or_else(|| Cow::Borrowed(between_quotes()), Cow::Owned);
    Ok(Prefix { value, len })
}

/// A literal that was decoded.
struct Decoded {
    /// The value, or `None` when it is the text between the quotes,
    /// unchanged.
    value: Option<Vec<u8>>,
    /// How many bytes the literal is.
    len: usize,
}

/// Decodes `literal`. `None` means that the value is the text between the
/// quotes, unchanged. `is_utf8` says that `literal` is known to be UTF-8.
fn decode(literal: &[u8], is_utf8: bool) -> Result<Option<Vec<u8>>, UnquoteError> {
    let Decoded { value, len } = decode_prefix(literal, is_utf8)?;
    if len == literal.len() {
        Ok(value)
    } else {
        Err(UnquoteError::Syntax)
    }
}

/// Decodes the literal that `text` starts with.
fn decode_prefix(text: &[u8], is_utf8: bool) -> Result<Decoded, UnquoteError> {
    let (&quote, rest) = text.split_first().ok_or(UnquoteError::Syntax)?;
    let close = rest.iter().position(|&byte| byte == quote);
    let (inner, _) = close
        .and_then(|close| rest.split_at_checked(close))
        .ok_or(UnquoteError::Syntax)?;
    // The literal when its first closing quote ends it.
    let plain = |value| Decoded {
        value,
        len: inner.len() + 2,
    };
    match quote {
        b'`' if !inner.contains(&b'\r') => Ok(plain(None)),
        b'`' => {
            let value = inner.iter().copied().filter(|&byte| byte != b'\r');
            Ok(plain(Some(value.collect())))
        }
        b'"' | b'\'' => {
            let escaped = inner.contains(&b'\\') || inner.contains(&b'\n');
            if escaped || !is_plain(quote, inner, is_utf8) {
                let mut input = rest;
                let value = decode_escaped(quote, &mut input)?;
                Ok(Decoded {
                    value: Some(value),
                    len: text.len() - input.len(),
                })
            } else {
                Ok(plain(None))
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
/// `input` is the literal after its opening `quote`, and moves past the
/// closing one.
fn decode_escaped(quote: u8, input: &mut &[u8]) -> Result<Vec<u8>, UnquoteError> {
    let mut value = Vec::with_capacity(input.len());
    while let Some(&first) = input.first()
        && first != quote
    {
        push_unit(input, quote, &mut value)?;
        if first == b'\n' {
            return Err(UnquoteError::Syntax);
        }
        if quote == b'\'' {
            break;
        }
    }
    match input.split_first() {
        Some((&closing, after)) if closing == quote => {
            *input = after;
            Ok(value)
        }
        _ => Err(UnquoteError::Syntax),
    }
}

/// What a character or an escape sequence of a literal stands for.
enum Unit {
    /// One byte: an ASCII character, a `\x` escape or an octal escape.
    Byte(u32),
    /// A character, which a string holds as UTF-8.
    Char(char),
}

/// Decodes the character or escape sequence at the start of `input` and
/// moves `input` past it. This is `strconv.UnquoteChar`, but for the
/// quote that stands unescaped, which the callers see to.
fn next_unit(input: &mut &[u8], quote: u8) -> Result<Unit, UnquoteError> {
    let (&first, tail) = input.split_first().ok_or(UnquoteError::Syntax)?;
    if first.is_ascii() && first != b'\\' {
        *input = tail;
        return Ok(Unit::Byte(u32::from(first)));
    }
    if !first.is_ascii() {
        let (ch, width) = gounicode::decode_first(input).ok_or(UnquoteError::Syntax)?;
        *input = input.get(width..).unwrap_or_default();
        return Ok(Unit::Char(ch));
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
            return Ok(Unit::Char(ch));
        }
        _ => return Err(UnquoteError::Syntax),
    };
    Ok(Unit::Byte(u32::from(byte)))
}

/// Decodes the character or escape sequence at the start of `input`, appends
/// what it stands for to `value`, and moves `input` past it.
///
/// An ASCII character, a `\x` escape and an octal escape stand for one byte.
/// Every other character and escape stands for a character, stored as UTF-8.
fn push_unit(input: &mut &[u8], quote: u8, value: &mut Vec<u8>) -> Result<(), UnquoteError> {
    match next_unit(input, quote)? {
        Unit::Byte(code) => value.push(byte(code)?),
        Unit::Char(ch) => push_char(value, ch),
    }
    Ok(())
}

/// The value of the character or escape sequence that `text` starts with,
/// as `strconv.UnquoteChar` gives it.
///
/// It is a code point, or the byte that an ASCII character, a `\x` escape
/// or an octal escape stands for. A byte that is not UTF-8 is U+FFFD. What
/// follows in `text` is not read. `quote` is the quote of the literal that
/// `text` is the inside of.
///
/// # Errors
///
/// [`UnquoteError::Syntax`] when `text` is empty, starts with `quote`
/// unescaped, or starts with a backslash and no escape sequence of Go.
pub fn unquote_char(text: &[u8], quote: u8) -> Result<u32, UnquoteError> {
    unquote_first(text, quote).map(|(value, _)| value)
}

/// The value [`unquote_char`] gives for the start of `text`, and how
/// many bytes of `text` spell it: where the tail of
/// `strconv.UnquoteChar` starts.
///
/// # Errors
///
/// Those of [`unquote_char`].
pub fn unquote_first(text: &[u8], quote: u8) -> Result<(u32, usize), UnquoteError> {
    if text.first() == Some(&quote) && matches!(quote, b'\'' | b'"') {
        return Err(UnquoteError::Syntax);
    }
    let mut input = text;
    let value = match next_unit(&mut input, quote)? {
        Unit::Byte(code) => code,
        Unit::Char(ch) => u32::from(ch),
    };
    Ok((value, text.len() - input.len()))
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
