//! Bytes as hexadecimal text: two lower-case digits for each byte, as Go's
//! `encoding/hex` writes them.

use std::fmt::Write as _;

/// `bytes` as hexadecimal text.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(text, "{byte:02x}").unwrap_or_default();
    }
    text
}

/// The bytes that the hexadecimal text `text` spells, or `None` when it has
/// an odd length or a character that is not a hexadecimal digit.
#[must_use]
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let digits = text
        .chars()
        .map(|digit| u8::try_from(digit.to_digit(16)?).ok())
        .collect::<Option<Vec<u8>>>()?;
    let (pairs, rest) = digits.as_chunks::<2>();
    rest.is_empty()
        .then(|| pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn every_byte_survives_a_round_trip() {
        let bytes: Vec<u8> = (0..=u8::MAX).collect();
        let text = encode(&bytes);
        assert_eq!(text.len(), 512, "two digits a byte");
        assert!(
            text.starts_with("000102") && text.ends_with("fdfeff"),
            "{text}"
        );
        assert_eq!(decode(&text), Some(bytes), "decoded");
    }

    #[test]
    fn upper_case_digits_are_read() {
        assert_eq!(decode("C3a9"), Some(vec![0xc3, 0xa9]), "mixed case");
        assert_eq!(decode(""), Some(Vec::new()), "empty");
    }

    #[test]
    fn text_that_is_not_hexadecimal_is_refused() {
        assert_eq!(decode("abc"), None, "odd length");
        assert_eq!(decode("zz"), None, "not a digit");
    }
}
