//! White space as Go's `unicode.IsSpace` and `bytes.TrimSpace` have it.

use super::decode_first;

/// Whether `ch` is white space, as `unicode.IsSpace` reports: the ASCII
/// tab, line feed, vertical tab, form feed, carriage return and space,
/// U+0085, U+00A0 and the characters with the `White_Space` property.
#[must_use]
pub const fn is_space(ch: char) -> bool {
    matches!(
        ch,
        '\t'..='\r'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// The last character of `bytes` and its encoded length, as
/// `utf8.DecodeLastRune` reports them: when the bytes do not end in a
/// whole encoding, the last byte alone is U+FFFD.
fn decode_last(bytes: &[u8]) -> Option<(char, usize)> {
    let whole = (1..=bytes.len().min(4)).find_map(|length| {
        let (_, tail) = bytes.split_at(bytes.len() - length);
        let mut chars = std::str::from_utf8(tail).ok()?.chars();
        let ch = chars.next()?;
        chars.next().is_none().then_some((ch, length))
    });
    whole.or_else(|| bytes.last().map(|_| (char::REPLACEMENT_CHARACTER, 1)))
}

/// `bytes` without the white space at its start and end, as
/// `bytes.TrimSpace` and `strings.TrimSpace` cut it. A byte that is not
/// UTF-8 is not white space.
#[must_use]
pub fn trim_space(bytes: &[u8]) -> &[u8] {
    let mut rest = bytes;
    while let Some((ch, size)) = decode_first(rest)
        && is_space(ch)
    {
        rest = rest.get(size..).unwrap_or_default();
    }
    while let Some((ch, size)) = decode_last(rest)
        && is_space(ch)
    {
        rest = rest.get(..rest.len() - size).unwrap_or_default();
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::{is_space, trim_space};

    /// Texts and what Go 1.27.0's `bytes.TrimSpace` leaves of them.
    const TRIMMED: [[&[u8]; 2]; 15] = [
        [b"", b""],
        [b" ", b""],
        [b" a ", b"a"],
        [b"\t\n\x0b\x0c\r a b \r\n", b"a b"],
        ["\u{a0}a\u{a0}".as_bytes(), b"a"],
        ["\u{85}\u{3000}a\u{2028}\u{2029}".as_bytes(), b"a"],
        [b"a\xa0", b"a\xa0"],
        [b"\xa0a", b"\xa0a"],
        [b"a\xc2", b"a\xc2"],
        [b"\xc2\xa0\xc2a\xc2\xa0 \xc2", b"\xc2a\xc2\xa0 \xc2"],
        [
            "\u{200b}a\u{200b}".as_bytes(),
            "\u{200b}a\u{200b}".as_bytes(),
        ],
        [b" \xff ", b"\xff"],
        [
            "a\u{1680} \u{205f}\u{202f}\u{2000}\u{200a}".as_bytes(),
            b"a",
        ],
        [b"\x1ca\x1f", b"\x1ca\x1f"],
        [b"\xe3\x80\x80a\xe3\x80", b"a\xe3\x80"],
    ];

    #[test]
    fn white_space_is_the_set_go_reports() {
        // Counted with Go 1.27.0 over every code point.
        let spaces = (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|&ch| is_space(ch));
        let (count, sum) = spaces.fold((0, 0), |(count, sum), ch| (count + 1, sum + u32::from(ch)));
        assert_eq!((count, sum), (25, 141_586));
    }

    #[test]
    fn trimming_cuts_what_go_cuts() {
        for [text, want] in TRIMMED {
            assert_eq!(trim_space(text), want, "{}", text.escape_ascii());
        }
    }
}
