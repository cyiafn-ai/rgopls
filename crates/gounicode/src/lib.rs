//! Unicode character classes and case folding exactly as Go defines them,
//! and UTF-8 decoding with Go's handling of invalid bytes.
//!
//! The standard library's `char` predicates answer different questions
//! (`is_alphabetic` accepts combining marks, `is_numeric` accepts fractions),
//! and it has no simple case folding at all, so identifiers, quoted strings
//! and case-insensitive regular expressions would differ from gopls without
//! these tables.

mod digit;
mod fold;
mod letter;
mod lower;
mod lowering;
mod names;
mod print;
mod punct;
mod space;
mod table;
mod upper;

use std::borrow::Cow;
use std::cmp::Ordering;

pub use lowering::{lower_str, to_lower};
pub use names::name;
pub use punct::is_punct;
pub use space::{
    Fields, decode_last, fields, is_space, trim_space, trim_space_end, trim_space_start,
};
pub use table::{Table, table};

/// A set of characters as sorted inclusive ranges, split at U+10000 so that
/// the common half fits in 16 bits.
struct Class {
    bmp: &'static [u16],
    astral: &'static [u32],
}

/// Go's `unicode.IsLetter`.
const LETTER: Class = Class {
    bmp: &letter::BMP,
    astral: &letter::ASTRAL,
};
/// Go's `unicode.IsDigit`.
const DIGIT: Class = Class {
    bmp: &digit::BMP,
    astral: &digit::ASTRAL,
};
/// Go's `unicode.IsUpper`.
const UPPER: Class = Class {
    bmp: &upper::BMP,
    astral: &upper::ASTRAL,
};
/// The members of Go's `strconv.IsPrint` that are in neither [`LETTER`] nor
/// [`DIGIT`]: marks, other numbers, punctuation and symbols.
const OTHER_PRINT: Class = Class {
    bmp: &print::BMP,
    astral: &print::ASTRAL,
};

impl Class {
    /// Whether `ch` is in the class.
    fn contains(&self, ch: char) -> bool {
        let code = u32::from(ch);
        u16::try_from(code).map_or_else(
            |_| in_ranges(self.astral, code),
            |unit| in_ranges(self.bmp, unit),
        )
    }
}

/// Whether one of the `low, high` pairs of `pairs` holds `value`.
fn in_ranges<T: Copy + Ord>(pairs: &[T], value: T) -> bool {
    let (ranges, _) = pairs.as_chunks::<2>();
    ranges
        .binary_search_by(|&[low, high]| {
            if high < value {
                Ordering::Less
            } else if low > value {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// Whether `ch` is a letter (category L), as `unicode.IsLetter` reports.
#[must_use]
pub fn is_letter(ch: char) -> bool {
    if ch.is_ascii() {
        return ch.is_ascii_alphabetic();
    }
    LETTER.contains(ch)
}

/// Whether `ch` is a decimal digit (category Nd), as `unicode.IsDigit`
/// reports.
#[must_use]
pub fn is_digit(ch: char) -> bool {
    if ch.is_ascii() {
        return ch.is_ascii_digit();
    }
    DIGIT.contains(ch)
}

/// Whether `ch` is an upper case letter (category Lu), as `unicode.IsUpper`
/// reports.
#[must_use]
pub fn is_upper(ch: char) -> bool {
    if ch.is_ascii() {
        return ch.is_ascii_uppercase();
    }
    UPPER.contains(ch)
}

/// Whether `ch` is a lower case letter (category Ll), as `unicode.IsLower`
/// reports.
///
/// For a letter outside ASCII it reads the packed table of the category
/// from its start, so it is for a question that is rarely asked.
#[must_use]
pub fn is_lower(ch: char) -> bool {
    if ch.is_ascii() {
        return ch.is_ascii_lowercase();
    }
    let code = u32::from(ch);
    table("Ll").is_some_and(|mut ranges| ranges.any(|range| range.contains(&code)))
}

/// Whether Go prints `ch` as itself in a quoted string, as `strconv.IsPrint`
/// reports: letters, marks, numbers, punctuation, symbols and the ASCII
/// space.
#[must_use]
pub fn is_print(ch: char) -> bool {
    if ch.is_ascii() {
        return ch == ' ' || ch.is_ascii_graphic();
    }
    LETTER.contains(ch) || DIGIT.contains(ch) || OTHER_PRINT.contains(ch)
}

/// The first character that folds to another one. Below it, [`simple_fold`]
/// returns its argument.
pub const FOLD_MIN: char = fold::MIN;
/// The last character that folds to another one. Above it, [`simple_fold`]
/// returns its argument.
pub const FOLD_MAX: char = fold::MAX;

/// The next character in the case-folding orbit of `ch`, as
/// `unicode.SimpleFold` reports it.
///
/// That is the smallest character above `ch` that is equal to it when case
/// is ignored, or the smallest one overall when there is none above. A
/// character with no case variants folds to itself.
///
/// `simple_fold('A')` is `'a'` and `simple_fold('a')` is `'A'`. The orbit of
/// `'k'` has three members: `'K'`, `'k'` and `'\u{212A}'`, the Kelvin sign.
#[must_use]
pub fn simple_fold(ch: char) -> char {
    let code = u32::from(ch).cast_signed();
    let folded = folding_run(code)
        .filter(|&[low, _, _]| low <= code)
        .map(|[low, _, delta]| {
            if delta != 0 {
                code + delta
            } else if (code - low) % 2 == 0 {
                code + 1
            } else {
                code - 1
            }
        });
    folded
        .and_then(|code| u32::try_from(code).ok())
        .and_then(char::from_u32)
        .unwrap_or(ch)
}

/// Whether `first` and `second` are the same text when case does not
/// count, as `strings.EqualFold`: each character of one is in the
/// folding orbit of the character at its place in the other.
#[must_use]
pub fn equal_fold(first: &str, second: &str) -> bool {
    let mut others = second.chars();
    let same = first
        .chars()
        .all(|ch| others.next().is_some_and(|other| folds_to(ch, other)));
    same && others.next().is_none()
}

/// Whether two characters are in one folding orbit.
fn folds_to(ch: char, other: char) -> bool {
    let (low, high) = (ch.min(other), ch.max(other));
    if high.is_ascii() {
        return low == high || high == low.to_ascii_lowercase();
    }
    // The orbit goes up from `low` and then wraps around to its start.
    let mut next = simple_fold(low);
    while next != low && next < high {
        next = simple_fold(next);
    }
    next == high
}

/// The first run of [`fold::RUNS`] that ends at or after `code`.
fn folding_run(code: i32) -> Option<[i32; 3]> {
    let (runs, _) = fold::RUNS.as_chunks::<3>();
    let before = runs.partition_point(|&[_, high, _]| high < code);
    runs.get(before).copied()
}

/// The first character at or after the code point `from` that
/// [`simple_fold`] changes, so that a caller can visit the characters with
/// case variants in a range without asking about each one.
#[must_use]
pub fn next_folding(from: u32) -> Option<char> {
    let code = i32::try_from(from).ok()?;
    let [low, _, _] = folding_run(code)?;
    u32::try_from(low.max(code)).ok().and_then(char::from_u32)
}

/// The first character of `bytes` and its encoded length, as
/// `utf8.DecodeRune` reports them: a byte that starts no valid encoding
/// decodes as U+FFFD with length 1. `None` when `bytes` is empty.
#[must_use]
pub fn decode_first(bytes: &[u8]) -> Option<(char, usize)> {
    if let Some(&byte) = bytes.first()
        && byte.is_ascii()
    {
        return Some((char::from(byte), 1));
    }
    let head = bytes.get(..4).unwrap_or(bytes);
    let chunk = head.utf8_chunks().next()?;
    let decoded = chunk
        .valid()
        .chars()
        .next()
        .map_or((char::REPLACEMENT_CHARACTER, 1), |ch| (ch, ch.len_utf8()));
    Some(decoded)
}

/// How many characters `bytes` holds, as `utf8.RuneCount` counts them:
/// each byte that is not part of a valid encoding is one character.
#[must_use]
pub fn rune_count(bytes: &[u8]) -> usize {
    if bytes.is_ascii() {
        // Most text is ASCII, and this test reads a word at a time.
        return bytes.len();
    }
    let chunks = bytes.utf8_chunks();
    chunks
        .map(|chunk| chunk.valid().chars().count() + chunk.invalid().len())
        .sum()
}

/// `bytes` as text, with U+FFFD for each byte that is not UTF-8.
///
/// This is how Go reads a string one character at a time. It is what
/// `[]rune(s)` holds and what Go's JSON encoder writes, so it is how a Go
/// string with such bytes reaches an editor. `String::from_utf8_lossy`
/// differs: it writes one U+FFFD for a whole cut-off encoding, where Go
/// writes one for each byte.
#[must_use]
pub fn lossy(bytes: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = str::from_utf8(bytes) {
        return Cow::Borrowed(text);
    }
    let mut text = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER));
    }
    Cow::Owned(text)
}

#[cfg(test)]
mod tests {
    use super::{
        FOLD_MAX, FOLD_MIN, decode_first, equal_fold, is_digit, is_letter, is_lower, is_print,
        is_upper, lossy, next_folding, rune_count, simple_fold,
    };

    /// Byte strings that are not all UTF-8.
    const COUNTED: [&[u8]; 14] = [
        b"",
        b"abc",
        "\u{e9}\u{4e16}\u{1f600}".as_bytes(),
        b"\xff",
        b"a\xe3\x80b",
        b"\xe3\x80",
        b"\xf0\x90\x80",
        b"\xe0\x80\x80",
        b"\xed\xa0\x80",
        b"\xc2",
        b"\x80\x80a",
        b"\xf4\x90\x80\x80",
        b"x\xc0\xafy",
        b"\xef\xbf\xbd",
    ];

    /// What Go 1.27.0's `utf8.RuneCount` says of each.
    const COUNTS: [usize; 14] = [0, 3, 3, 1, 4, 2, 3, 3, 3, 1, 3, 4, 4, 1];

    /// What Go 1.27.0's `string([]rune(s))` makes of each.
    const LOSSY: [&str; 14] = [
        "",
        "abc",
        "\u{e9}\u{4e16}\u{1f600}",
        "\u{fffd}",
        "a\u{fffd}\u{fffd}b",
        "\u{fffd}\u{fffd}",
        "\u{fffd}\u{fffd}\u{fffd}",
        "\u{fffd}\u{fffd}\u{fffd}",
        "\u{fffd}\u{fffd}\u{fffd}",
        "\u{fffd}",
        "\u{fffd}\u{fffd}a",
        "\u{fffd}\u{fffd}\u{fffd}\u{fffd}",
        "x\u{fffd}\u{fffd}y",
        "\u{fffd}",
    ];

    /// How many characters `predicate` accepts, and the sum of their code
    /// points.
    fn census(predicate: fn(char) -> bool) -> (usize, u64) {
        (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|&ch| predicate(ch))
            .fold((0, 0), |(count, sum), ch| {
                (count + 1, sum + u64::from(u32::from(ch)))
            })
    }

    #[test]
    fn every_class_has_the_members_go_reports() {
        // Counted with Go 1.27.0 (Unicode 17.0.0) over every code point.
        assert_eq!(census(is_letter), (145_672, 16_169_005_246), "letter");
        assert_eq!(census(is_digit), (770, 40_623_335), "digit");
        assert_eq!(census(is_upper), (1886, 89_399_941), "upper");
        // Every letter of the category Ll has the property Lowercase, which
        // is what Rust reports, so only those are asked: `is_lower` reads a
        // packed table for each.
        let lower = |ch: char| ch.is_lowercase() && is_lower(ch);
        assert_eq!(census(lower), (2283, 107_102_796), "lower");
        assert_eq!(census(is_print), (159_613, 17_258_563_829), "print");
    }

    #[test]
    fn classes_follow_go_where_the_standard_library_differs() {
        // U+0903 is a spacing mark: alphabetic to Rust, not a letter to Go.
        assert!(!is_letter('\u{903}'), "DEVANAGARI SIGN VISARGA");
        // U+2160 is a letter number: upper case and numeric to Rust only.
        assert!(!is_upper('\u{2160}'), "ROMAN NUMERAL ONE is not Lu");
        assert!(!is_digit('\u{2160}'), "ROMAN NUMERAL ONE is not Nd");
        assert!(!is_digit('\u{bd}'), "VULGAR FRACTION ONE HALF is not Nd");
        assert!(is_digit('\u{664}'), "ARABIC-INDIC DIGIT FOUR");
        assert!(is_letter('ŝ') && is_letter('世'), "letters");
        assert!(is_upper('Ä') && !is_upper('ä'), "case");
        // U+00AA is another letter with the property Lowercase: lower case
        // to Rust only.
        assert!(
            is_lower('ä') && !is_lower('Ä') && !is_lower('\u{aa}'),
            "lower"
        );
        for ch in ['\u{a0}', '\u{ad}', '\u{3000}', '\u{7f}', '\n', '\u{feff}'] {
            assert!(!is_print(ch), "U+{:04X} is not printable", u32::from(ch));
        }
        assert!(is_print(' ') && is_print('☺') && is_print('~'), "printable");
    }

    #[test]
    fn texts_are_equal_under_folding_as_go_says() {
        let equal = [
            ("", ""),
            ("Go", "GO"),
            ("method", "Method"),
            ("K", "\u{212a}"),
            ("\u{212a}elvin", "kELVIN"),
            ("stra\u{17f}se", "STRASSE"),
            ("\u{3c3}\u{3c2}", "\u{3a3}\u{3a3}"),
            ("\u{c9}lan", "\u{e9}LAN"),
        ];
        for (first, second) in equal {
            assert!(equal_fold(first, second), "{first:?} {second:?}");
            assert!(equal_fold(second, first), "{second:?} {first:?}");
        }
        let different = [
            ("a", ""),
            ("a", "ab"),
            ("a", "b"),
            ("A", "B"),
            ("A", "b"),
            ("[", "{"),
            ("@", "`"),
            ("\u{df}", "ss"),
            ("\u{e9}", "e"),
            ("\u{3c3}", "\u{3c4}"),
            ("k", "\u{212b}"),
        ];
        for (first, second) in different {
            assert!(!equal_fold(first, second), "{first:?} {second:?}");
            assert!(!equal_fold(second, first), "{second:?} {first:?}");
        }
    }

    #[test]
    fn folding_walks_the_orbits_go_reports() {
        let orbits: [&[char]; 6] = [
            &['A', 'a'],
            &['K', 'k', '\u{212a}'],
            &['S', 's', '\u{17f}'],
            &['\u{df}', '\u{1e9e}'],
            &['\u{3a3}', '\u{3c2}', '\u{3c3}'],
            &['\u{1c4}', '\u{1c5}', '\u{1c6}'],
        ];
        for orbit in orbits {
            let mut shifted = orbit.to_vec();
            shifted.rotate_left(1);
            let folded: Vec<char> = orbit.iter().copied().map(simple_fold).collect();
            assert_eq!(folded, shifted, "orbit of {:?}", orbit.first());
        }
        for ch in ['1', '_', '\u{130}', '\u{131}', '世', char::MAX] {
            assert_eq!(
                simple_fold(ch),
                ch,
                "U+{:04X} has no variants",
                u32::from(ch)
            );
        }
    }

    #[test]
    fn folding_changes_the_characters_go_reports() {
        // Counted with Go 1.27.0 (Unicode 17.0.0) over every code point: how
        // many characters fold to another one, and the sum of what they
        // fold to.
        let moved = (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|&ch| simple_fold(ch) != ch);
        let (count, sum, first, last) = moved.fold((0, 0, char::MAX, '\0'), |acc, ch| {
            let (count, sum, first, last) = acc;
            let folded = u64::from(u32::from(simple_fold(ch)));
            (count + 1, sum + folded, first.min(ch), last.max(ch))
        });
        assert_eq!((count, sum), (2994, 75_629_568), "folding census");
        assert_eq!((first, last), (FOLD_MIN, FOLD_MAX), "folding bounds");
    }

    #[test]
    fn the_next_folding_character_is_the_next_one_folding_changes() {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(ch) = next_folding(from) {
            found.push(ch);
            from = u32::from(ch) + 1;
        }
        let all = (0..=u32::from(char::MAX)).filter_map(char::from_u32);
        let moved: Vec<char> = all.filter(|&ch| simple_fold(ch) != ch).collect();
        assert_eq!(found.len(), 2994, "characters that fold");
        assert!(found == moved, "every one, in order");
        assert_eq!(next_folding(u32::MAX), None, "past every code point");
    }

    #[test]
    fn decoding_reports_an_invalid_byte_as_one_replacement_character() {
        let valid: [&str; 4] = ["a", "世界", "\u{10ffff}", "\u{fffd}!"];
        for text in valid {
            let first = text.chars().next().unwrap();
            let want = Some((first, first.len_utf8()));
            assert_eq!(decode_first(text.as_bytes()), want, "{text}");
        }
        let invalid: [&[u8]; 5] = [
            b"\x80abc",
            b"\xe4\xb8",
            b"\xed\xa0\x80",
            b"\xff",
            b"\xc0\x80",
        ];
        for bytes in invalid {
            let want = Some((char::REPLACEMENT_CHARACTER, 1));
            assert_eq!(decode_first(bytes), want, "{}", bytes.escape_ascii());
        }
        assert_eq!(decode_first(b""), None, "empty input");
    }

    #[test]
    fn counting_takes_each_invalid_byte_as_one_character() {
        for (bytes, want) in COUNTED.into_iter().zip(COUNTS) {
            assert_eq!(rune_count(bytes), want, "{}", bytes.escape_ascii());
        }
    }

    #[test]
    fn lossy_text_has_one_mark_for_each_invalid_byte() {
        for (bytes, want) in COUNTED.into_iter().zip(LOSSY) {
            assert_eq!(lossy(bytes), want, "{}", bytes.escape_ascii());
        }
    }
}
