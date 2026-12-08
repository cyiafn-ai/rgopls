//! Repetition: `*`, `+`, `?` and `{n,m}`.

use super::cursor::Cursor;
use super::tree::Tree;
use super::{Flags, Parser};
use crate::ast::{Bounds, Node};
use crate::fault::{Code, SyntaxError};

/// The most copies of one thing that Go lets nested counts ask for.
const MAX_REPEAT: u32 = 1000;

/// A count in braces.
#[derive(Clone, Copy)]
enum Count {
    Value(u32),
    /// A number too long to bother reading.
    TooBig,
}

impl Count {
    const fn in_range(self) -> Option<u32> {
        match self {
            Self::Value(value) if value <= MAX_REPEAT => Some(value),
            Self::Value(_) | Self::TooBig => None,
        }
    }
}

/// The counts of a `{n,m}`: the minimum, and the maximum unless the form is
/// `{n,}`.
struct Counts {
    min: Count,
    max: Option<Count>,
}

/// Reads `*`, `+` or `?`.
pub fn operator(parser: &mut Parser<'_>, byte: u8) -> Result<(), SyntaxError> {
    let start = parser.cursor.pos;
    parser.cursor.pos += 1;
    let (min, max) = match byte {
        b'*' => (0, None),
        b'+' => (1, None),
        _ => (0, Some(1)),
    };
    repeat(parser, min, max, start)
}

/// Reads `{n}`, `{n,}` or `{n,m}` and reports whether it was one of them.
/// A `{` that starts none of them is a literal.
pub fn braces(parser: &mut Parser<'_>) -> Result<bool, SyntaxError> {
    let start = parser.cursor.pos;
    let Some(counts) = counts(&mut parser.cursor) else {
        parser.cursor.pos = start + 1;
        parser.push_literal(u32::from('{'));
        return Ok(false);
    };
    let max = counts.max.map(Count::in_range);
    let bounds = match (counts.min.in_range(), max) {
        (Some(min), None) => Some((min, None)),
        (Some(min), Some(Some(max))) if min <= max => Some((min, Some(max))),
        _ => None,
    };
    let Some((min, max)) = bounds else {
        return Err(parser.cursor.fail(Code::InvalidRepeatSize, start));
    };
    repeat(parser, min, max, start)?;
    Ok(true)
}

/// Reads the counts of a `{n,m}`. `None` if the text is not a repetition.
fn counts(cursor: &mut Cursor<'_>) -> Option<Counts> {
    cursor.pos += 1;
    let min = count(cursor)?;
    let max = if !cursor.eat(b',') {
        Some(min)
    } else if cursor.peek() == Some(b'}') {
        None
    } else {
        Some(count(cursor)?)
    };
    cursor.eat(b'}').then_some(Counts { min, max })
}

/// Reads a decimal number with no leading zero.
fn count(cursor: &mut Cursor<'_>) -> Option<Count> {
    let rest = cursor.rest();
    let length = rest.bytes().take_while(u8::is_ascii_digit).count();
    let digits = rest.get(..length)?;
    if digits.is_empty() || (length > 1 && digits.starts_with('0')) {
        return None;
    }
    cursor.pos += length;
    let value = digits.parse().ok().filter(|&value| value < 100_000_000);
    Some(value.map_or(Count::TooBig, Count::Value))
}

/// Replaces the last piece with itself repeated. `start` is where the
/// operator began; the cursor is after it and before a `?` that makes it
/// lazy.
fn repeat(
    parser: &mut Parser<'_>,
    min: u32,
    max: Option<u32>,
    start: usize,
) -> Result<(), SyntaxError> {
    let lazy = parser.flags.has(Flags::LAZY) != parser.cursor.eat(b'?');
    if let Some(previous) = parser.last_repeat {
        return Err(parser.cursor.fail(Code::InvalidRepeatOp, previous));
    }
    let Some(piece) = parser.frame.pieces.pop() else {
        return Err(parser.cursor.fail(Code::MissingRepeatArgument, start));
    };
    let greedy = !lazy;
    let tree = parser.checked(Tree::repeat(Bounds { min, max, greedy }, piece))?;
    let counted = min >= 2 || max.is_some_and(|max| max >= 2);
    if counted && !fits(&tree.node, MAX_REPEAT) {
        return Err(parser.cursor.fail(Code::InvalidRepeatSize, start));
    }
    parser.frame.pieces.push(tree);
    Ok(())
}

/// Whether the counts nested in `node` multiply to no more than `budget`
/// copies of the innermost thing.
fn fits(node: &Node, budget: u32) -> bool {
    let mut budget = budget;
    let subs = match node {
        Node::Repeat(bounds, sub) => {
            let most = bounds.max.unwrap_or(bounds.min);
            if bounds.max == Some(0) {
                return true;
            }
            if most > budget {
                return false;
            }
            budget = budget.checked_div(most).unwrap_or(budget);
            std::slice::from_ref(&**sub)
        }
        Node::Capture(_, sub) => std::slice::from_ref(&**sub),
        Node::Concat(subs) | Node::Alternate(subs) => subs.as_slice(),
        Node::Empty | Node::Class(_) | Node::Assert(_) => &[],
    };
    subs.iter().all(|sub| fits(sub, budget))
}
