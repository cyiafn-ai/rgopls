//! The words of a recorded program.
//!
//! Several recorders write the input of a record as a program: words
//! with a space between two. A word holds arbitrary bytes escaped.

/// The bytes that a word of a program stands for.
///
/// A recorder writes a byte that is not a visible ASCII character, and
/// the percent sign, as `%` and two hexadecimal digits. `None` when a
/// `%` is not followed by two.
#[must_use]
pub fn unescape(word: &str) -> Option<Vec<u8>> {
    let mut pieces = word.split('%');
    let mut bytes = pieces.next()?.as_bytes().to_vec();
    for piece in pieces {
        let (digits, rest) = piece.split_at_checked(2)?;
        bytes.extend(hexcode::decode(digits)?);
        bytes.extend_from_slice(rest.as_bytes());
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::unescape;

    #[test]
    fn an_escaped_byte_is_two_digits_after_a_percent_sign() {
        assert_eq!(unescape("a%20b%25").as_deref(), Some(&b"a b%"[..]));
        assert_eq!(unescape("").as_deref(), Some(&b""[..]));
        assert_eq!(unescape("%c3%a9"), Some("é".as_bytes().to_vec()));
        assert_eq!(unescape("%2"), None);
        assert_eq!(unescape("%zz"), None);
    }
}
