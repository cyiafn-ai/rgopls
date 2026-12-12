//! gopls's parse of a Go file for an answer: its `parsego.Parse`, which
//! mends the tree of a file with syntax errors so that the answers still
//! find their way in it.
//!
//! `fix_ast` changes the tree where the parser gave up on a statement or
//! an expression, and `fix_src` adds the text the parser missed most:
//! braces after `if x` and a name after `x.`. Each change of text is
//! parsed again, ten times at most.

mod added;
mod nodes;
mod snippet;
mod text;
mod walk;

use gosyntax::parser::{Mode, Parsed, parse_file};
use gosyntax::scanner::Error;

pub use text::Text;

/// One kind of change gopls makes: its `FixType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Braces after the head of a block.
    Curlies,
    /// A `_` after a `.` that ends an expression.
    DanglingSelector,
    /// A `defer` or `go` statement made of a bad statement.
    DeferOrGo,
    /// An array type made of a bad expression.
    ArrayType,
    /// The init statement of an `if`, `for` or `switch` taken for its
    /// condition.
    Init,
    /// A keyword selected after a `.`.
    PhantomSelector,
    /// The closing brace of an empty `switch` or `select` moved down a
    /// line.
    EmptySwitch,
}

/// What [`parse`] gives: the text and the tree that the answers read.
#[derive(Debug)]
pub struct Mended {
    /// The text with gopls's additions, where it has any.
    pub src: Option<Vec<u8>>,
    /// The tree of the text, mended, and the scanner's tables of the text.
    pub parsed: Parsed,
    /// The syntax errors of the text as it was given: gopls's `ParseErr`.
    pub errors: Vec<Error>,
    /// The changes, in the order gopls makes them.
    pub fixes: Vec<Fix>,
    /// Whether the text was changed ten times and could still be
    /// changed. gopls then logs the last change, which nothing here
    /// does yet.
    pub stuck: bool,
}

/// How many times gopls changes the text at most.
const ROUNDS: usize = 10;

/// Parses `src` and mends what it can, as gopls's `parsego.Parse` in its
/// `Full` mode.
#[must_use]
pub fn parse(src: &[u8]) -> Mended {
    let mut parsed = full(src);
    let errors = parsed.errors.clone();
    let mut mended = Mended {
        src: None,
        parsed: Parsed::default(),
        errors,
        fixes: Vec::new(),
        stuck: false,
    };
    if mended.errors.is_empty() {
        mended.parsed = parsed;
        return mended;
    }
    let (mut text, mut changed) = (src.to_vec(), false);
    walk::fix_ast(&mut parsed, &text, &mut mended.fixes);
    for round in 0..ROUNDS {
        let Some((next, fix)) = walk::fix_src(&parsed, &text) else {
            break;
        };
        mended.stuck = round + 1 == ROUNDS;
        parsed = full(&next);
        text = next;
        mended.fixes.push(fix);
        changed = true;
        if parsed.errors.is_empty() {
            break;
        }
        walk::fix_ast(&mut parsed, &text, &mut mended.fixes);
    }
    mended.parsed = parsed;
    mended.src = changed.then_some(text);
    mended
}

/// Parses `src` in the mode gopls parses a file for an answer: its
/// `parsego.Full`, without Go's `SkipObjectResolution`, which the parser
/// here has no need of.
#[must_use]
pub fn full(src: &[u8]) -> Parsed {
    parse_file(src, Mode::ALL_ERRORS | Mode::PARSE_COMMENTS)
}

#[cfg(test)]
mod tests;
