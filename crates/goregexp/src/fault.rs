//! Why a pattern was rejected, worded as Go's `regexp/syntax` words it.

use std::fmt;

/// What is wrong with a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// A `(` with no matching `)`.
    MissingParen,
    /// A `)` with no matching `(`.
    UnexpectedParen,
    /// A `[` with no matching `]`.
    MissingBracket,
    /// A character class range such as `z-a`, or an unknown `[:name:]`.
    InvalidCharRange,
    /// A backslash escape that Go does not have.
    InvalidEscape,
    /// A named group whose name is malformed or already used.
    InvalidNamedCapture,
    /// A `(?` sequence that Go does not support.
    InvalidPerlOp,
    /// A repetition operator applied to another one, as in `a**`.
    InvalidRepeatOp,
    /// A repeat count over 1000, or `{n,m}` with `n` above `m`.
    InvalidRepeatSize,
    /// A repetition operator with nothing before it.
    MissingRepeatArgument,
    /// A backslash at the very end of the pattern.
    TrailingBackslash,
    /// Groups nested deeper than Go allows.
    NestingDepth,
    /// A pattern whose compiled form would be too large.
    Large,
    /// A `\p` or `\P` Unicode class. Go supports these, and this engine does
    /// not, because the standard library has no Unicode tables for them.
    UnsupportedUnicodeClass,
}

impl Code {
    const fn as_str(self) -> &'static str {
        match self {
            Self::MissingParen => "missing closing )",
            Self::UnexpectedParen => "unexpected )",
            Self::MissingBracket => "missing closing ]",
            Self::InvalidCharRange => "invalid character class range",
            Self::InvalidEscape => "invalid escape sequence",
            Self::InvalidNamedCapture => "invalid named capture",
            Self::InvalidPerlOp => "invalid or unsupported Perl syntax",
            Self::InvalidRepeatOp => "invalid nested repetition operator",
            Self::InvalidRepeatSize => "invalid repeat count",
            Self::MissingRepeatArgument => "missing argument to repetition operator",
            Self::TrailingBackslash => "trailing backslash at end of expression",
            Self::NestingDepth => "expression nests too deeply",
            Self::Large => "expression too large",
            Self::UnsupportedUnicodeClass => "unsupported Unicode character class",
        }
    }
}

/// A pattern that does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// What is wrong.
    pub code: Code,
    /// The part of the pattern that is wrong.
    pub expr: String,
}

impl SyntaxError {
    pub(crate) fn new(code: Code, expr: &str) -> Self {
        let expr = expr.to_owned();
        Self { code, expr }
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { code, expr } = self;
        write!(f, "error parsing regexp: {}: `{expr}`", code.as_str())
    }
}

impl std::error::Error for SyntaxError {}
