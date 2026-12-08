//! Quoting: a port of `strconv.Quote` and `strconv.QuoteRune`.

use crate::unicode;

/// `text` as a double-quoted Go string literal, as `strconv.Quote` writes it:
/// printable characters as they are, and escapes for the rest.
#[must_use]
pub fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for ch in text.chars() {
        push_escaped(&mut quoted, ch, '"');
    }
    quoted.push('"');
    quoted
}

/// `ch` as a single-quoted Go rune literal, as `strconv.QuoteRune` writes it.
#[must_use]
pub fn quote_rune(ch: char) -> String {
    let mut quoted = String::with_capacity(6);
    quoted.push('\'');
    push_escaped(&mut quoted, ch, '\'');
    quoted.push('\'');
    quoted
}

/// Whether `ch` is printable as Go's `unicode.IsPrint` defines it: letters,
/// marks, numbers, punctuation, symbols and the ASCII space.
#[must_use]
pub fn is_print(ch: char) -> bool {
    unicode::is_print(ch)
}

/// The Go string `text` as a double-quoted literal, as [`quote`] writes it,
/// with a `\x` escape for each byte that is not UTF-8.
#[must_use]
pub fn quote_bytes(text: &[u8]) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for chunk in text.utf8_chunks() {
        for ch in chunk.valid().chars() {
            push_escaped(&mut quoted, ch, '"');
        }
        for &byte in chunk.invalid() {
            push_hex_escape(&mut quoted, 'x', u32::from(byte), 2);
        }
    }
    quoted.push('"');
    quoted
}

/// Appends `ch` to `quoted`, escaped for a literal delimited by `delimiter`.
fn push_escaped(quoted: &mut String, ch: char, delimiter: char) {
    if ch == delimiter || ch == '\\' {
        quoted.push('\\');
        quoted.push(ch);
    } else if unicode::is_print(ch) {
        quoted.push(ch);
    } else {
        push_escape(quoted, ch);
    }
}

/// Appends the escape sequence of the unprintable character `ch`.
fn push_escape(quoted: &mut String, ch: char) {
    let code = u32::from(ch);
    let short = match ch {
        '\x07' => "\\a",
        '\x08' => "\\b",
        '\x0C' => "\\f",
        '\n' => "\\n",
        '\r' => "\\r",
        '\t' => "\\t",
        '\x0B' => "\\v",
        _ if ch.is_ascii() => return push_hex_escape(quoted, 'x', code, 2),
        _ if code < 0x1_0000 => return push_hex_escape(quoted, 'u', code, 4),
        _ => return push_hex_escape(quoted, 'U', code, 8),
    };
    quoted.push_str(short);
}

/// Appends a backslash, `kind`, and `value` as `width` lower-case
/// hexadecimal digits.
fn push_hex_escape(quoted: &mut String, kind: char, value: u32, width: u32) {
    quoted.push('\\');
    quoted.push(kind);
    for shift in (0..width).rev() {
        let nibble = (value >> (4 * shift)) & 0xF;
        quoted.push(char::from_digit(nibble, 16).unwrap_or('0'));
    }
}
