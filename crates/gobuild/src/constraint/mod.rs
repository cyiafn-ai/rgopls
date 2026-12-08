//! Build constraints: a port of `go/build/constraint`.
//!
//! A constraint is a `//go:build` line with an expression of tags, `!`,
//! `&&`, `||` and parentheses, or an old `// +build` line, where a space
//! is "or" and a comma is "and". Both parse to an [`Expr`].

mod lex;
mod plus;
mod version;

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use gounicode::trim_space;

pub use plus::plus_build_lines;
pub use version::go_version;

/// A build constraint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    /// One tag, such as `linux` or `cgo`.
    Tag(Box<str>),
    /// `!x`.
    Not(Box<Self>),
    /// `x && y`.
    And(Box<Self>, Box<Self>),
    /// `x || y`.
    Or(Box<Self>, Box<Self>),
}

impl Expr {
    /// Whether the constraint holds, where `ok` says which tags do.
    ///
    /// Like Go, it asks about every tag, also when one side of an `&&` or
    /// `||` has already decided the answer, so that `ok` sees them all.
    pub fn eval<F>(&self, ok: &mut F) -> bool
    where
        F: FnMut(&str) -> bool,
    {
        match self {
            Self::Tag(tag) => ok(tag),
            Self::Not(x) => !x.eval(ok),
            Self::And(x, y) => {
                let (x, y) = (x.eval(ok), y.eval(ok));
                x && y
            }
            Self::Or(x, y) => {
                let (x, y) = (x.eval(ok), y.eval(ok));
                x || y
            }
        }
    }

    /// Writes the expression in parentheses when `wrap` says so.
    fn write(&self, f: &mut Formatter<'_>, wrap: bool) -> fmt::Result {
        if !wrap {
            return self.fmt(f);
        }
        f.write_str("(")?;
        self.fmt(f)?;
        f.write_str(")")
    }
}

/// The expression in the syntax of a `//go:build` line.
impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tag(tag) => f.write_str(tag),
            Self::Not(x) => {
                f.write_str("!")?;
                x.write(f, matches!(**x, Self::And(..) | Self::Or(..)))
            }
            Self::And(x, y) => {
                x.write(f, matches!(**x, Self::Or(..)))?;
                f.write_str(" && ")?;
                y.write(f, matches!(**y, Self::Or(..)))
            }
            Self::Or(x, y) => {
                x.write(f, matches!(**x, Self::And(..)))?;
                f.write_str(" || ")?;
                y.write(f, matches!(**y, Self::And(..)))
            }
        }
    }
}

/// [`Expr::And`] or [`Expr::Or`].
type Join = fn(Box<Expr>, Box<Expr>) -> Expr;

/// `x` and `y` under `join`, or `y` alone when it is the first operand.
fn chain(x: Option<Expr>, y: Expr, join: Join) -> Expr {
    match x {
        Some(x) => join(Box::new(x), Box::new(y)),
        None => y,
    }
}

/// What is wrong with the expression of a `//go:build` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// A token where another was expected.
    UnexpectedToken,
    /// The line ends where a tag was expected.
    UnexpectedEnd,
    /// More than a thousand operands.
    TooLarge,
    /// `!!`.
    DoubleNegation,
    /// A `(` without its `)`.
    MissingParen,
    /// A character that starts no token.
    InvalidCharacter,
}

/// Why a line is no build constraint. It prints as Go's error does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// Neither a `//go:build` nor a `// +build` line.
    NotConstraint,
    /// A `//go:build` line with a bad expression: Go's `SyntaxError`.
    Syntax {
        /// The offset in the expression, not in the line, of the mistake.
        offset: usize,
        /// The mistake.
        what: Syntax,
        /// The token or the character that is wrong, for the two
        /// mistakes that are about one.
        near: Box<str>,
    },
    /// More than `// +build` lines can say.
    TooComplex,
}

impl Display for Invalid {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (what, near) = match self {
            Self::NotConstraint => return f.write_str("not a build constraint"),
            Self::TooComplex => return f.write_str("expression too complex for // +build lines"),
            Self::Syntax { what, near, .. } => (what, near),
        };
        match what {
            Syntax::UnexpectedToken => write!(f, "unexpected token {near}"),
            Syntax::UnexpectedEnd => f.write_str("unexpected end of expression"),
            Syntax::TooLarge => f.write_str("build expression too large"),
            Syntax::DoubleNegation => f.write_str("double negation not allowed"),
            Syntax::MissingParen => f.write_str("missing close paren"),
            Syntax::InvalidCharacter => write!(f, "invalid syntax at {near}"),
        }
    }
}

impl Error for Invalid {}

/// Parses a `//go:build` or `// +build` line: Go's `Parse`.
///
/// # Errors
///
/// When the line is neither, or its expression is wrong.
pub fn parse(line: &[u8]) -> Result<Expr, Invalid> {
    if let Some(text) = split_go_build(line) {
        return lex::parse(text);
    }
    if let Some(text) = split_plus_build(line) {
        return plus::parse(text);
    }
    Err(Invalid::NotConstraint)
}

/// Whether `line` is a `//go:build` line, well formed or not: Go's
/// `IsGoBuild`.
#[must_use]
pub fn is_go_build(line: &[u8]) -> bool {
    split_go_build(line).is_some()
}

/// Whether `line` is a `// +build` line: Go's `IsPlusBuild`.
#[must_use]
pub fn is_plus_build(line: &[u8]) -> bool {
    split_plus_build(line).is_some()
}

const GO_BUILD: &[u8] = b"//go:build";
const PLUS_BUILD: &[u8] = b"+build";

/// `line` without the line feed at its end, unless it is more than one
/// line.
fn one_line(line: &[u8]) -> Option<&[u8]> {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    (!line.contains(&b'\n')).then_some(line)
}

/// What follows `keyword` at the start of `line`, trimmed. The keyword
/// ends the line or has white space after it.
fn after<'a>(line: &'a [u8], keyword: &[u8]) -> Option<&'a [u8]> {
    let rest = line.strip_prefix(keyword)?;
    let trimmed = trim_space(rest);
    (rest.is_empty() || trimmed.len() < rest.len()).then_some(trimmed)
}

/// The expression of a `//go:build` line.
fn split_go_build(line: &[u8]) -> Option<&[u8]> {
    // The line is trimmed at its end only: a space before `//` makes it
    // another comment.
    let line = one_line(line)?;
    line.starts_with(GO_BUILD)
        .then(|| after(trim_space(line), GO_BUILD))?
}

/// The clauses of a `// +build` line.
fn split_plus_build(line: &[u8]) -> Option<&[u8]> {
    after(trim_space(one_line(line)?.strip_prefix(b"//")?), PLUS_BUILD)
}
