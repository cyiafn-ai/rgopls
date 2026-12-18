//! gopls's `fuzzy.SymbolMatcher`: a fast match of a pattern against a
//! qualified symbol such as `example.com/pkg.Type.Field`, weighted
//! towards its right end.

use gounicode::to_lower;

/// The size of the buffers, so that a `u8` indexes them.
const SIZE: usize = 256;

/// The rune starts a segment: it follows a `/` or a `.`.
const SEGMENT_START: u32 = 1;
/// The rune starts a word by the rules of camel case.
const WORD_START: u32 = 1 << 1;
/// The rune is a `/` or a `.`.
const SEPARATOR: u32 = 1 << 2;
/// The rune is a capital.
const UPPER: u32 = 1 << 3;

/// The most segments from the right that the score counts.
const MAX_SEGMENTS: u8 = 3;

/// Matches one pattern against symbols, one at a time. Like Go's, it
/// keeps its buffers between symbols, and a symbol with no runes reads
/// what the one before left in them.
#[derive(Debug)]
pub struct SymbolMatcher {
    pattern: [char; SIZE],
    pattern_len: u8,
    input: [char; SIZE],
    roles: [u32; SIZE],
    segments: [u8; SIZE],
}

/// Whether a matched rune follows a matched rune.
#[derive(Clone, Copy, Debug)]
enum Streak {
    /// It does not.
    None,
    /// It does, and more of the pattern is to come.
    Inside,
    /// It does, and it is the pattern's last.
    Ends,
}

/// Reads entry `at` of a buffer.
fn read<T: Copy + Default>(buffer: &[T; SIZE], at: u8) -> T {
    buffer.get(usize::from(at)).copied().unwrap_or_default()
}

/// Writes entry `at` of a buffer.
fn write<T>(buffer: &mut [T; SIZE], at: u8, value: T) {
    if let Some(slot) = buffer.get_mut(usize::from(at)) {
        *slot = value;
    }
}

impl SymbolMatcher {
    /// A matcher for the lower case of the first 255 runes of
    /// `pattern`. An empty pattern matches nothing.
    #[must_use]
    pub fn new(pattern: &str) -> Box<Self> {
        let mut matcher = Box::new(Self {
            pattern: ['\0'; SIZE],
            pattern_len: 0,
            input: ['\0'; SIZE],
            roles: [0; SIZE],
            segments: [0; SIZE],
        });
        for ch in pattern.chars() {
            write(&mut matcher.pattern, matcher.pattern_len, to_lower(ch));
            matcher.pattern_len += 1;
            if matcher.pattern_len == 255 || usize::from(matcher.pattern_len) == pattern.len() {
                break;
            }
        }
        matcher
    }

    /// The right-most match of the pattern in the symbol that `chunks`
    /// spell when joined: the offset in runes where it starts and its
    /// score, above 0 and at most 1. `None` when there is none.
    pub fn score_chunks(&mut self, chunks: &[&str]) -> Option<(usize, f64)> {
        if self.pattern_len == 0 {
            return None;
        }
        let len = self.read_input(chunks);
        let start = self.rightmost(len)?;
        Some((usize::from(start), self.score(start, len)))
    }

    /// Fills the input buffer with the lower case of the runes of
    /// `chunks`, and the roles buffer, and returns how many it holds.
    fn read_input(&mut self, chunks: &[&str]) -> u8 {
        let mut len = 0_u8;
        let mut modifiers = WORD_START | SEGMENT_START;
        for ch in chunks.iter().flat_map(|chunk| chunk.chars()) {
            if ch == '.' || ch == '/' {
                modifiers |= SEPARATOR;
            }
            let lower = if ch.is_ascii() {
                ch.to_ascii_lowercase()
            } else {
                to_lower(ch)
            };
            if lower != ch {
                modifiers |= UPPER | self.capital_start(len);
            }
            write(&mut self.input, len, lower);
            write(&mut self.roles, len, modifiers);
            len += 1;
            modifiers = if modifiers & SEPARATOR == 0 {
                0
            } else {
                WORD_START | SEGMENT_START
            };
            if len == 255 {
                break;
            }
        }
        len
    }

    /// What a capital at `len` adds to its roles: it starts a word unless
    /// a capital is before it, so that `SNAKE_CASE_NAMES` do not rank high.
    fn capital_start(&self, len: u8) -> u32 {
        if len == 0 || read(&self.roles, len - 1) & UPPER == 0 {
            WORD_START
        } else {
            0
        }
    }

    /// Where the right-most match starts, found from the right, also
    /// counting the segments from the right of each rune on the way.
    fn rightmost(&mut self, len: u8) -> Option<u8> {
        let mut index = self.pattern_len - 1;
        let mut wanted = read(&self.pattern, index);
        let mut segment = 0;
        // With no input this starts at 255, as Go's uint8 does.
        let mut at = len.wrapping_sub(1);
        loop {
            if segment < MAX_SEGMENTS && read(&self.roles, at) & SEPARATOR != 0 {
                segment += 1;
            }
            write(&mut self.segments, at, segment);
            let hit = read(&self.input, at) == wanted;
            if hit && index == 0 {
                return Some(at);
            }
            if hit {
                index -= 1;
                wanted = read(&self.pattern, index);
            }
            if at == 0 {
                return None;
            }
            at -= 1;
        }
    }

    /// The score of the shortest match from `start`: the mean of a score
    /// for each matched rune.
    fn score(&self, start: u8, len: u8) -> f64 {
        let mut index = 0;
        let mut wanted = read(&self.pattern, index);
        let mut total = 0.0;
        let mut last_match = 255_u8;
        for at in start..len {
            if read(&self.input, at) != wanted {
                continue;
            }
            index += 1;
            let last = index >= self.pattern_len;
            wanted = read(&self.pattern, index);
            let streak = match (last_match == at.wrapping_sub(1), last) {
                (false, _) => Streak::None,
                (true, false) => Streak::Inside,
                (true, true) => Streak::Ends,
            };
            let base = self.base_score(at, len, streak);
            last_match = at;
            // Kept apart, so that no fused multiply-add rounds otherwise
            // than Go.
            let depth = f64::from(read(&self.segments, at)) * 0.1;
            let weight = 1.0 - depth;
            let rune_score = base * weight;
            total += rune_score;
            if last {
                break;
            }
        }
        total / f64::from(self.pattern_len)
    }

    /// The base score of the matched rune at `at`: 1 if it starts a
    /// segment, 0.9 if it starts a word or follows a matched rune (less
    /// if it ends the match), else 0.6.
    fn base_score(&self, at: u8, len: u8, streak: Streak) -> f64 {
        let role = read(&self.roles, at);
        if role & SEGMENT_START != 0 {
            return 1.0;
        }
        if role & WORD_START != 0 {
            return 0.9;
        }
        match streak {
            Streak::None => 0.6,
            Streak::Inside => 0.9,
            Streak::Ends => self.end_score(at, len),
        }
    }

    /// The base score of the last rune of a run that ends the match: a
    /// whole segment scores more than the start of a word, and that more
    /// than the start of anything else.
    fn end_score(&self, at: u8, len: u8) -> f64 {
        let next = read(&self.roles, at.wrapping_add(1));
        if at == len - 1 || next & SEPARATOR != 0 {
            0.9
        } else if next & WORD_START != 0 {
            0.8
        } else {
            0.7
        }
    }
}
