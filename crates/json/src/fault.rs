//! Syntax errors, worded as Go's `encoding/json` words them, because gopls
//! sends that text to editors.
//!
//! The wording is that of Go 1.27, where `encoding/json` reports errors
//! through `internal/jsonwire`.

use std::fmt::{self, Write as _};

use gosyntax::literal::{is_print, quote_bytes, quote_rune};

/// Why [`crate::parse()`] rejected its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// How many bytes were read when the error was found, as Go's
    /// `SyntaxError.Offset` counts them: the invalid text is included, and an
    /// input that ends too early counts up to its unfinished escape, character
    /// or number.
    pub offset: usize,
    /// What was wrong.
    pub kind: Kind,
}

/// The kind of a [`SyntaxError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The input ended inside a value.
    UnexpectedEnd,
    /// A character that cannot appear where it did.
    InvalidCharacter {
        /// The character.
        what: Rune,
        /// What the parser was reading.
        context: Context,
    },
    /// A backslash escape that JSON does not have.
    InvalidEscape(Escape),
    /// Arrays and objects nested deeper than [`crate::MAX_DEPTH`].
    MaxDepth,
}

/// The first character of some input, decoded as Go decodes a rune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rune {
    /// The character, or the byte as a character when `valid` is false.
    character: char,
    /// Whether the input held `character` as valid UTF-8.
    valid: bool,
}

impl Rune {
    /// How many input bytes the character took.
    pub(crate) const fn len(self) -> usize {
        if self.valid {
            self.character.len_utf8()
        } else {
            1
        }
    }

    /// The first character of `input`. Empty input gives a NUL byte.
    pub(crate) fn first(input: &[u8]) -> Self {
        let valid = input.utf8_chunks().next().map(|chunk| chunk.valid());
        let character = valid.and_then(|text| text.chars().next());
        let byte = char::from(input.first().copied().unwrap_or(0));
        Self {
            character: character.unwrap_or(byte),
            valid: character.is_some(),
        }
    }
}

/// The raw text of an invalid escape sequence: at most six bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escape {
    bytes: [u8; 6],
    len: usize,
}

impl Escape {
    /// The escape made of the first six bytes of `raw`, or all of it.
    pub(crate) fn new(raw: &[u8]) -> Self {
        let mut bytes = [0; 6];
        let len = raw.len().min(bytes.len());
        for (slot, &byte) in bytes.iter_mut().zip(raw) {
            *slot = byte;
        }
        Self { bytes, len }
    }

    /// The raw bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }
}

/// What the parser was reading when it met an invalid character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// The first byte of a value.
    BeginValue,
    /// The first byte of an object key.
    BeginKey,
    /// The colon after an object key.
    AfterKey,
    /// The comma or brace after an object member.
    AfterPair,
    /// The comma or bracket after an array element.
    AfterElement,
    /// Anything after the one top-level value.
    AfterTopLevel,
    /// The inside of a string.
    String,
    /// A number.
    Number,
    /// The letters of `true`, `false` or `null`.
    Literal {
        /// The word being read.
        word: &'static str,
        /// The byte that should have come next.
        expecting: u8,
    },
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            Kind::UnexpectedEnd => f.write_str("unexpected end of JSON input"),
            Kind::MaxDepth => f.write_str("exceeded max depth"),
            Kind::InvalidCharacter { what, context } => {
                write!(f, "invalid character {what} {context}")
            }
            Kind::InvalidEscape(escape) => {
                write!(f, "invalid escape sequence {escape} in string")
            }
        }
    }
}

impl std::error::Error for SyntaxError {}

impl fmt::Display for Rune {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.valid {
            f.write_str(&quote_rune(self.character))
        } else {
            write!(f, "'\\x{:x}'", u32::from(self.character))
        }
    }
}

impl fmt::Display for Escape {
    /// Writes the escape in backquotes when every character can be shown as
    /// it is, and as a Go string literal otherwise.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown_as_is = |character: char| {
            character != '`'
                && character != char::REPLACEMENT_CHARACTER
                && !character.is_whitespace()
                && is_print(character)
        };
        match str::from_utf8(self.as_bytes()) {
            Ok(text) if text.chars().all(shown_as_is) => {
                f.write_char('`')?;
                f.write_str(text)?;
                f.write_char('`')
            }
            Ok(_) | Err(_) => f.write_str(&quote_bytes(self.as_bytes())),
        }
    }
}

impl fmt::Display for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match *self {
            Self::BeginValue => "looking for beginning of value",
            Self::BeginKey => "looking for beginning of object key string",
            Self::AfterKey => "after object key",
            Self::AfterPair => "after object key:value pair",
            Self::AfterElement => "after array element",
            Self::AfterTopLevel => "after top-level value",
            Self::String => "in string",
            Self::Number => "in numeric literal",
            Self::Literal { word, expecting } => {
                let expecting = char::from(expecting);
                return write!(f, "in literal {word} (expecting '{expecting}')");
            }
        };
        f.write_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{Context, Escape, Kind, Rune, SyntaxError};

    /// Some input and how an error message shows it.
    struct Shown(&'static [u8], &'static str);

    fn message(input: &[u8], context: Context) -> String {
        let what = Rune::first(input);
        let kind = Kind::InvalidCharacter { what, context };
        SyntaxError { offset: 0, kind }.to_string()
    }

    #[test]
    fn characters_are_quoted_as_go_quotes_them() {
        let cases = [
            Shown(b"x", "'x'"),
            Shown(b"\"", "'\"'"),
            Shown(b"'", "'\\''"),
            Shown(b"\\", "'\\\\'"),
            Shown(b"\x01", "'\\x01'"),
            Shown(b"\n", "'\\n'"),
            Shown(b"\x7f", "'\\x7f'"),
            Shown(b"\xc3", "'\\xc3'"),
            Shown("é!".as_bytes(), "'é'"),
            Shown("\u{2029}".as_bytes(), "'\\u2029'"),
        ];
        for Shown(input, quoted) in cases {
            let want = format!("invalid character {quoted} looking for beginning of value");
            assert_eq!(
                message(input, Context::BeginValue),
                want,
                "input {input:x?}"
            );
        }
    }

    #[test]
    fn literal_context_names_the_expected_byte() {
        let context = Context::Literal {
            word: "null",
            expecting: b'l',
        };
        assert_eq!(
            message(b"#", context),
            "invalid character '#' in literal null (expecting 'l')",
            "literal context"
        );
    }

    #[test]
    fn escapes_are_backquoted_unless_they_need_escaping() {
        let cases = [
            Shown(b"\\s", "`\\s`"),
            Shown(b"\\u12g4", "`\\u12g4`"),
            Shown(b"\\udc0 ", "\"\\\\udc0 \""),
            Shown(b"\\\xc3", "\"\\\\\\xc3\""),
            Shown(b"\\`", "\"\\\\`\""),
        ];
        for Shown(raw, shown) in cases {
            let kind = Kind::InvalidEscape(Escape::new(raw));
            let got = SyntaxError { offset: 0, kind }.to_string();
            let want = format!("invalid escape sequence {shown} in string");
            assert_eq!(got, want, "escape {raw:x?}");
        }
    }
}
