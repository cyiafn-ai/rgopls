//! Punctuation as Go's `unicode.IsPunct` has it.

use super::table;

/// Whether `ch` is punctuation (category P), as `unicode.IsPunct` reports.
/// The ASCII symbols `$+<=>^` and the backtick, bar and tilde are not.
///
/// A character that is not ASCII is looked up in the packed table of the
/// category, from its start: ask only where such characters are rare.
#[must_use]
pub fn is_punct(ch: char) -> bool {
    if ch.is_ascii() {
        return matches!(
            ch,
            '!'..='#' | '%'..='*' | ','..='/' | ':' | ';' | '?' | '@' | '['..=']' | '_' | '{' | '}'
        );
    }
    let code = u32::from(ch);
    table("P").is_some_and(|mut ranges| ranges.any(|range| range.contains(&code)))
}

#[cfg(test)]
mod tests {
    use super::{is_punct, table};

    #[test]
    fn the_ascii_answers_are_those_of_the_table() {
        let listed: Vec<u32> = table("P").unwrap().flatten().collect();
        for code in 0..0x250_u32 {
            let ch = char::from_u32(code).unwrap();
            assert_eq!(is_punct(ch), listed.contains(&code), "U+{code:04X}");
        }
    }

    #[test]
    fn punctuation_beyond_ascii_is_found() {
        assert!(is_punct('\u{a1}'), "inverted exclamation mark");
        assert!(is_punct('\u{3002}'), "ideographic full stop");
        assert!(is_punct('\u{2014}'), "em dash");
        assert!(!is_punct('\u{b0}'), "degree sign");
        assert!(!is_punct('\u{e9}'), "e with acute");
        assert!(!is_punct('\u{fffd}'), "replacement character");
    }
}
