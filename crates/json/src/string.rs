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
    let plain = rest
        .iter()
        .take_while(|&&byte| byte != b'"' && byte != b'\\' && byte >= 0x20)
        .count();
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
struct Decoder<'a> {
    rest: &'a [u8],
    pos: usize,
    out: Vec<u8>,
}

impl Decoder<'_> {
    /// Decodes up to the closing quote and returns the bytes consumed.
    fn run(&mut self) -> Result<usize, SyntaxError> {
        loop {
            let byte = self.next()?;
            match byte {
                b'"' => return Ok(self.pos),
                b'\\' => self.escape()?,
                0x00..=0x1f => return Err(self.control_character()),
                _ => self.out.push(byte),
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
        self.out.push(decoded);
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
        self.out
            .extend_from_slice(character.encode_utf8(&mut utf8).as_bytes());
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
