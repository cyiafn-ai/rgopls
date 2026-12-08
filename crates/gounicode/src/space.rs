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
/// whole encoding, the last byte alone is U+FFFD. `None` when `bytes` is
/// empty.
#[must_use]
pub fn decode_last(bytes: &[u8]) -> Option<(char, usize)> {
    let whole = (1..=bytes.len().min(4)).find_map(|length| {
        let (_, tail) = bytes.split_at(bytes.len() - length);
        let mut chars = std::str::from_utf8(tail).ok()?.chars();
        let ch = chars.next()?;
        chars.next().is_none().then_some((ch, length))
    });
    whole.or_else(|| bytes.last().map(|_| (char::REPLACEMENT_CHARACTER, 1)))
}

/// `bytes` without the white space at its start, as
/// `bytes.TrimLeftFunc(bytes, unicode.IsSpace)` cuts it. A byte that is
/// not UTF-8 is not white space.
#[must_use]
pub fn trim_space_start(bytes: &[u8]) -> &[u8] {
    let mut rest = bytes;
    while let Some((ch, size)) = decode_first(rest)
        && is_space(ch)
    {
        rest = rest.get(size..).unwrap_or_default();
    }
    rest
}

/// `bytes` without the white space at its start and end, as
/// `bytes.TrimSpace` and `strings.TrimSpace` cut it. A byte that is not
/// UTF-8 is not white space.
#[must_use]
pub fn trim_space(bytes: &[u8]) -> &[u8] {
    trim_space_end(trim_space_start(bytes))
}

/// `bytes` without the white space at its end, as
/// `strings.TrimRightFunc(s, unicode.IsSpace)` cuts it. A byte that is
/// not UTF-8 is not white space.
#[must_use]
pub fn trim_space_end(bytes: &[u8]) -> &[u8] {
    let mut rest = bytes;
    while let Some((ch, size)) = decode_last(rest)
        && is_space(ch)
    {
        rest = rest.get(..rest.len() - size).unwrap_or_default();
    }
    rest
}

/// The pieces of `bytes` between runs of white space, as `bytes.Fields`
/// and `strings.Fields` split it. A byte that is not UTF-8 is not white
/// space.
#[must_use]
pub const fn fields(bytes: &[u8]) -> Fields<'_> {
    Fields { rest: bytes }
}

/// The iterator that [`fields`] returns.
#[derive(Clone, Debug)]
pub struct Fields<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Fields<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let rest = trim_space_start(self.rest);
        let mut len = 0;
        while let Some((ch, size)) = decode_first(rest.get(len..)?)
            && !is_space(ch)
        {
            len += size;
        }
        let (field, rest) = rest.split_at_checked(len)?;
        self.rest = rest;
        (!field.is_empty()).then_some(field)
    }
}

#[cfg(test)]
mod tests {
    use super::{fields, is_space, trim_space};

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

    /// Texts and the fields Go 1.27.0's `strings.Fields` finds in them.
    const TEXTS: [&[u8]; 15] = [
        b"",
        b" ",
        b"a",
        b" a ",
        b"a b",
        b"\t a\n\x0bb\x0c\rc ",
        "a\u{a0}b\u{3000}c".as_bytes(),
        "\u{85}a\u{2028}b\u{2029}".as_bytes(),
        b"a\xa0b",
        b"\xc2 \xa0",
        "a\u{200b}b c".as_bytes(),
        b" indirect; x",
        b"\xe3\x80\x80a\xe3\x80 b",
        b"a\x1cb\x1f c",
        "\u{1680}a\u{205f}\u{202f}b\u{2000}\u{200a}c".as_bytes(),
    ];

    /// The fields of each of [`TEXTS`].
    const FIELDS: [&[&[u8]]; 15] = [
        &[],
        &[],
        &[b"a"],
        &[b"a"],
        &[b"a", b"b"],
        &[b"a", b"b", b"c"],
        &[b"a", b"b", b"c"],
        &[b"a", b"b"],
        &[b"a\xa0b"],
        &[b"\xc2", b"\xa0"],
        &["a\u{200b}b".as_bytes(), b"c"],
        &[b"indirect;", b"x"],
        &[b"a\xe3\x80", b"b"],
        &[b"a\x1cb\x1f", b"c"],
        &[b"a", b"b", b"c"],
    ];

    #[test]
    fn fields_are_the_ones_go_finds() {
        for (text, want) in TEXTS.into_iter().zip(FIELDS) {
            let found: Vec<&[u8]> = fields(text).collect();
            assert_eq!(found, want, "{}", text.escape_ascii());
        }
    }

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
