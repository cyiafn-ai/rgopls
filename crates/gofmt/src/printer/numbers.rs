//! Literals that the printer writes in another form than the source has.

use std::borrow::Cow;

use gosyntax::literal::unquote_bytes;
use gosyntax::token::Token;
use gounicode::{is_print, is_space};

/// `value` with the last `upper` in it, if any, in lower case.
fn lowered(value: &[u8], upper: u8) -> Option<Vec<u8>> {
    let at = value.iter().rposition(|&byte| byte == upper)?;
    let mut text = value.to_vec();
    if let Some(byte) = text.get_mut(at) {
        *byte = upper.to_ascii_lowercase();
    }
    Some(text)
}

/// Go's `normalizedNumber`: the number literal `value` with its base
/// prefix and its exponent letter in lower case (`0X1P3` is `0x1p3`,
/// `1E3` is `1e3`), and an imaginary literal of decimal digits without
/// its leading zeros (`0123i` is `123i`). Hexadecimal digits stay.
pub fn normalized_number(kind: Token, value: &[u8]) -> Cow<'_, [u8]> {
    let number = matches!(kind, Token::Int | Token::Float | Token::Imag);
    let (Some(&second), true) = (value.get(1), number) else {
        return Cow::Borrowed(value);
    };
    let radix = value.first() == Some(&b'0');
    if radix && matches!(second, b'X' | b'x' | b'O' | b'o' | b'B' | b'b') {
        // Only a hexadecimal literal can have an exponent here, and a
        // `p` starts it.
        let hex = second.eq_ignore_ascii_case(&b'x');
        let mut text = lowered(value, b'P').filter(|_| hex);
        if second.is_ascii_uppercase() {
            let prefix = text.get_or_insert_with(|| value.to_vec());
            if let Some(byte) = prefix.get_mut(1) {
                *byte = second.to_ascii_lowercase();
            }
        }
        return text.map_or(Cow::Borrowed(value), Cow::Owned);
    }
    if let Some(text) = lowered(value, b'E') {
        return Cow::Owned(text);
    }
    let whole = !value.iter().any(|&byte| byte == b'.' || byte == b'e');
    if value.last() == Some(&b'i') && whole {
        let zeros = value
            .iter()
            .take_while(|&&byte| byte == b'0' || byte == b'_');
        let rest = value.get(zeros.count()..).unwrap_or_default();
        return Cow::Borrowed(if rest == b"i" { b"0i" } else { rest });
    }
    Cow::Borrowed(value)
}

/// The value of the string literal `value` when it is an import path
/// that the language allows: not empty, and of letters, marks, numbers,
/// punctuation and symbols without a few of ASCII and U+FFFD.
fn legal_path(kind: Token, value: &[u8]) -> Option<Cow<'_, [u8]>> {
    const ILLEGAL: &str = "!\"#$%&'()*,:;<=>?[\\]^{|}`\u{fffd}";
    if kind != Token::String {
        return None;
    }
    let path = unquote_bytes(value).ok()?;
    let text = std::str::from_utf8(&path).ok()?;
    let legal = |ch: char| is_print(ch) && !is_space(ch) && !ILLEGAL.contains(ch);
    (!text.is_empty() && text.chars().all(legal)).then_some(path)
}

/// Go's `sanitizeImportPath`: an import path in double quotes, when its
/// value is a path that the language allows. Any other stays as it is.
pub fn sanitize_import_path(kind: Token, value: &[u8]) -> Cow<'_, [u8]> {
    let Some(path) = legal_path(kind, value) else {
        return Cow::Borrowed(value);
    };
    let inner = value
        .strip_prefix(b"\"")
        .and_then(|rest| rest.strip_suffix(b"\""));
    if inner == Some(&path) {
        return Cow::Borrowed(value);
    }
    Cow::Owned([b"\"", &*path, b"\""].concat())
}
