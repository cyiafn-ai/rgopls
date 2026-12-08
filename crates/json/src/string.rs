//! Decoding of string literals.

use std::borrow::Cow;

use crate::fault::{Context, Escape, Kind, Rune, SyntaxError};

/// A decoded string literal.
pub struct Decoded<'a> {
    /// The string's value.
    pub text: Cow<'a, str>,
    /// How many input bytes the literal took after its opening quote, closing
    /// quote included.
    pub consumed: usize,
}

/// Decodes the string literal whose opening quote comes just before `rest`.
/// Error offsets count from the start of `rest`.
pub fn decode(rest: &[u8]) -> Result<Decoded<'_>, SyntaxError> {
    let plain = plain_run(rest);
    let (head, tail) = rest.split_at_checked(plain).unwrap_or((rest, &[]));
    if tail.first() == Some(&b'"') {
        let text = lossy(head);
        let consumed = plain + 1;
        return Ok(Decoded { text, consumed });
    }
    let mut decoder = Decoder {
        rest,
        pos: plain,
        out: Vec::with_capacity(rest.len().min(plain + 64)),
    };
    decoder.out.extend_from_slice(head);
    let consumed = decoder.run()?;
    let text = Cow::Owned(lossy(&decoder.out).into_owned());
    Ok(Decoded { text, consumed })
}

/// Checks the string literal whose opening quote comes just before `rest`
/// and returns how many bytes it takes after that quote, closing quote
/// included. It finds the errors [`decode`] finds, at the same offsets.
pub fn skip(rest: &[u8]) -> Result<usize, SyntaxError> {
    let pos = plain_run(rest);
    if rest.get(pos) == Some(&b'"') {
        return Ok(pos + 1);
    }
    let out = Discard;
    Decoder { rest, pos, out }.run()
}

/// How many bytes at the start of `rest` stand for themselves: no quote, no
/// backslash and no control character.
///
/// Source text in a message is long runs of such bytes, so they are
/// tested eight at a time.
fn plain_run(rest: &[u8]) -> usize {
    let (words, tail) = rest.as_chunks::<8>();
    let mut run = 0;
    for &word in words {
        let stops = stops(u64::from_le_bytes(word));
        if stops != 0 {
            // The lowest mark is in the first byte that stops the run.
            return run + usize::try_from(stops.trailing_zeros() / 8).unwrap_or_default();
        }
        run += 8;
    }
    let plain = |&&byte: &&u8| byte != b'"' && byte != b'\\' && byte >= 0x20;
    run + tail.iter().take_while(plain).count()
}

/// A word with the lowest bit of each byte set.
const LOW: u64 = 0x0101_0101_0101_0101;
/// A word with the highest bit of each byte set.
const HIGH: u64 = LOW << 7;

/// Marks the bytes of `word` that do not stand for themselves in a string
/// literal: zero if there is none, and else a word whose lowest set bit
/// is the top bit of the first such byte, counting from the low end. A
/// byte is a certain character when the two differ by less than one.
const fn stops(word: u64) -> u64 {
    let control = below(word, 0x20);
    let quote = below(word ^ (LOW * 0x22), 1);
    let backslash = below(word ^ (LOW * 0x5c), 1);
    control | quote | backslash
}

/// Marks the bytes of `word` that are below `bound`, which is at most
/// 128, with their top bit. The lowest mark is exact; above it there can
/// be marks on other bytes.
///
/// Subtracting `bound` from every byte at once borrows from the next byte
/// only where a byte is below it, and there the top bit of the byte comes
/// out set although it was not set before.
const fn below(word: u64, bound: u64) -> u64 {
    word.wrapping_sub(LOW * bound) & !word & HIGH
}

/// Where the bytes of a decoded literal go.
trait Sink {
    fn extend(&mut self, bytes: &[u8]);
}

impl Sink for Vec<u8> {
    fn extend(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes);
    }
}

/// The sink of [`skip`], which keeps nothing.
struct Discard;

impl Sink for Discard {
    fn extend(&mut self, _bytes: &[u8]) {}
}

/// `bytes` as text, with U+FFFD for each byte that is not part of valid
/// UTF-8, which is how Go replaces them.
fn lossy(bytes: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = str::from_utf8(bytes) {
        return Cow::Borrowed(text);
    }
    let mut text = String::with_capacity(bytes.len() + 8);
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER));
    }
    Cow::Owned(text)
}

/// The slow path: a literal with escapes, copied into `out` piece by piece.
struct Decoder<'a, O> {
    rest: &'a [u8],
    pos: usize,
    out: O,
}

impl<O: Sink> Decoder<'_, O> {
    /// Decodes up to the closing quote and returns the bytes consumed.
    fn run(&mut self) -> Result<usize, SyntaxError> {
        loop {
            let rest = self.rest.get(self.pos..).unwrap_or_default();
            let plain = rest.get(..plain_run(rest)).unwrap_or_default();
            self.out.extend(plain);
            self.pos += plain.len();
            match self.next()? {
                b'"' => return Ok(self.pos),
                b'\\' => self.escape()?,
                _ => return Err(self.control_character()),
            }
        }
    }

    /// Decodes the escape whose backslash was just read.
    fn escape(&mut self) -> Result<(), SyntaxError> {
        let start = self.pos - 1;
        let Some(&byte) = self.rest.get(self.pos) else {
            return Err(Self::unexpected_end(start));
        };
        self.pos += 1;
        let decoded = match byte {
            b'"' | b'\\' | b'/' => byte,
            b'b' => 0x08,
            b'f' => 0x0c,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'u' => return self.unicode_escape(start),
            _ => return Err(self.invalid_escape(start, 2)),
        };
        self.out.extend(&[decoded]);
        Ok(())
    }

    /// Decodes the rest of a `\u` escape, pairing surrogates as Go does: a
    /// high surrogate followed by an escaped low one is one character, and
    /// any other surrogate is U+FFFD.
    fn unicode_escape(&mut self, start: usize) -> Result<(), SyntaxError> {
        let unit = self.hex4(start)?;
        let character = match unit {
            0xd800..=0xdbff => self
                .low_surrogate()
                .map_or(char::REPLACEMENT_CHARACTER, |low| {
                    let code = 0x1_0000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
                    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                }),
            _ => char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER),
        };
        let mut utf8 = [0; 4];
        self.out.extend(character.encode_utf8(&mut utf8).as_bytes());
        Ok(())
    }

    /// Reads an escaped low surrogate if one comes next, and nothing otherwise.
    fn low_surrogate(&mut self) -> Option<u32> {
        let escape = self.rest.get(self.pos..self.pos + 6)?;
        let digits = escape.strip_prefix(b"\\u")?;
        let unit = u32::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()?;
        if !(0xdc00..=0xdfff).contains(&unit) || digits.iter().any(|byte| !byte.is_ascii_hexdigit())
        {
            return None;
        }
        self.pos += 6;
        Some(unit)
    }

    /// Reads the four hexadecimal digits of the `\u` escape at `start`.
    ///
    /// As in Go, an escape cut short by the end of the input is an unexpected
    /// end only while what there is of it could still become valid.
    fn hex4(&mut self, start: usize) -> Result<u32, SyntaxError> {
        let Some(digits) = self.rest.get(self.pos..self.pos + 4) else {
            let partial = self.rest.get(self.pos..).unwrap_or_default();
            if partial.iter().all(u8::is_ascii_hexdigit) {
                return Err(Self::unexpected_end(start));
            }
            return Err(self.invalid_escape(start, 6));
        };
        let valid = digits.iter().all(u8::is_ascii_hexdigit);
        let unit = str::from_utf8(digits)
            .ok()
            .filter(|_| valid)
            .and_then(|digits| u32::from_str_radix(digits, 16).ok());
        let Some(unit) = unit else {
            return Err(self.invalid_escape(start, 6));
        };
        self.pos += 4;
        Ok(unit)
    }

    /// Reads the next byte of the literal.
    fn next(&mut self) -> Result<u8, SyntaxError> {
        let Some(&byte) = self.rest.get(self.pos) else {
            return Err(Self::unexpected_end(self.unfinished_character()));
        };
        self.pos += 1;
        Ok(byte)
    }

    /// Where the input stops being usable: the start of a multi-byte
    /// character that the end of the input cut short, or the end itself.
    fn unfinished_character(&self) -> usize {
        let end = self.rest.len();
        let Some(tail) = self.rest.utf8_chunks().last() else {
            return end;
        };
        let cut_short =
            str::from_utf8(tail.invalid()).is_err_and(|error| error.error_len().is_none());
        if cut_short {
            end - tail.invalid().len()
        } else {
            end
        }
    }

    const fn unexpected_end(offset: usize) -> SyntaxError {
        let kind = Kind::UnexpectedEnd;
        SyntaxError { offset, kind }
    }

    /// The error for the control character that was just read.
    fn control_character(&self) -> SyntaxError {
        let offset = self.pos;
        let rest = self.rest.get(offset - 1..).unwrap_or_default();
        let what = Rune::first(rest);
        let context = Context::String;
        let kind = Kind::InvalidCharacter { what, context };
        SyntaxError { offset, kind }
    }

    /// The error for the escape at `start`, of which at most `len` bytes are
    /// reported.
    fn invalid_escape(&self, start: usize, len: usize) -> SyntaxError {
        let end = self.rest.len().min(start + len);
        let raw = self.rest.get(start..end).unwrap_or_default();
        let kind = Kind::InvalidEscape(Escape::new(raw));
        SyntaxError { offset: end, kind }
    }
}

#[cfg(test)]
mod tests {
    use super::plain_run;

    /// The definition that [`plain_run`] must agree with, a byte at a time.
    fn one_by_one(text: &[u8]) -> usize {
        let plain = |&&byte: &&u8| byte != b'"' && byte != b'\\' && byte >= 0x20;
        text.iter().take_while(plain).count()
    }

    /// `filler` repeated `len` times, with `changes` put in at their
    /// offsets.
    fn text(filler: u8, len: usize, changes: [(usize, u8); 2]) -> Vec<u8> {
        let mut text = vec![filler; len];
        for (at, byte) in changes {
            if let Some(slot) = text.get_mut(at) {
                *slot = byte;
            }
        }
        text
    }

    /// Bytes next to the ones that end a run, and bytes with the top bit
    /// set, which the test of eight bytes at once must not mistake.
    const FILLERS: [u8; 10] = [b'a', 0x20, 0x21, 0x23, 0x5b, 0x5d, 0x7f, 0x80, 0xa2, 0xff];

    /// Every pair of numbers below `limit`.
    fn pairs(limit: usize) -> impl Iterator<Item = [usize; 2]> {
        (0..limit).flat_map(move |first| (0..limit).map(move |second| [first, second]))
    }

    fn check(text: &[u8]) {
        assert_eq!(plain_run(text), one_by_one(text), "{text:?}");
    }

    #[test]
    fn a_run_ends_at_the_first_byte_that_does_not_stand_for_itself() {
        let every_byte = |filler, len, at| {
            for byte in 0..=u8::MAX {
                check(&text(filler, len, [(at, byte); 2]));
            }
        };
        for filler in FILLERS {
            for [len, at] in pairs(25) {
                every_byte(filler, len, at);
            }
        }
    }

    #[test]
    fn a_run_ends_at_the_first_of_two_such_bytes() {
        const BYTES: [u8; 11] = [
            0x00, 0x01, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x5b, 0x5c, 0x5d, 0x80,
        ];
        let every_two = |filler, first, second| {
            for (one, two) in BYTES.iter().flat_map(|one| BYTES.map(|two| (*one, two))) {
                check(&text(filler, 17, [(first, one), (second, two)]));
            }
        };
        for filler in FILLERS {
            for [first, second] in pairs(17) {
                every_two(filler, first, second);
            }
        }
    }
}
