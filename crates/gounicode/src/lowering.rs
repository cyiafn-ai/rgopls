//! `unicode.ToLower`: the lower case of a character as Go has it.

use crate::lower::RUNS;

/// The lower case of `ch`, as Go's `unicode.ToLower` gives it: one
/// character, from Go's table, so `'\u{130}'` (İ) is `'i'`.
///
/// `char::to_lowercase` cannot stand in. It gives two characters for
/// U+0130 and follows the Unicode version of the Rust toolchain, which
/// already lowers characters that Go 1.27 leaves alone.
#[must_use]
pub fn to_lower(ch: char) -> char {
    if ch.is_ascii() {
        return ch.to_ascii_lowercase();
    }
    let code = u32::from(ch).cast_signed();
    let (runs, _) = RUNS.as_chunks::<4>();
    let before = runs.partition_point(|&[_, high, _, _]| high < code);
    runs.get(before)
        .filter(|&&[low, _, step, _]| low <= code && (code - low) % step == 0)
        .and_then(|&[_, _, _, delta]| u32::try_from(code + delta).ok())
        .and_then(char::from_u32)
        .unwrap_or(ch)
}

/// `text` in lower case, as Go's `strings.ToLower` gives it: each
/// character by [`to_lower`].
#[must_use]
pub fn lower_str(text: &str) -> String {
    text.chars().map(to_lower).collect()
}

#[cfg(test)]
mod tests {
    use super::to_lower;

    #[test]
    fn every_character_goes_to_the_lower_case_go_gives() {
        // Go 1.27.0 lowers 1,488 characters, and the sum over them of
        // seven times the character plus its lower case is this.
        let (mut count, mut sum) = (0_u32, 0_u64);
        for ch in (0..=0x10_FFFF).filter_map(char::from_u32) {
            let lower = to_lower(ch);
            if lower != ch {
                count += 1;
                sum += 7 * u64::from(ch) + u64::from(lower);
            }
        }
        assert_eq!((count, sum), (1_488, 293_760_757));
        assert_eq!(to_lower('\u{130}'), 'i');
        assert_eq!(to_lower('\u{212A}'), 'k');
        assert_eq!(to_lower('\u{17F}'), '\u{17F}');
    }
}
