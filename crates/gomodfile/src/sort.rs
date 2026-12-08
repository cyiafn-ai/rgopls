//! The order of the lines of a block: Go's `SortBlocks` without the
//! duplicates, and its three ways to compare lines.

use std::cmp::Ordering;

use crate::edit::Moves;
use crate::tree::{FileSyntax, Line, LineBlock, LineId, Stmt};

/// How the lines of a block compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// Token by token, as bytes.
    Tokens,
    /// A path as bytes, and then a version as a version.
    Exclude,
    /// Versions and intervals of them, the highest first.
    Retract,
}

/// The tokens of a line, as bytes.
fn words<'file>(file: &'file FileSyntax, line: &Line) -> impl Iterator<Item = &'file [u8]> {
    let tokens = file.tokens(line.tokens).iter();
    tokens.map(|&token| file.text(token))
}

/// The bytes of a version as the text that `gosemver` compares. Bytes
/// that are not UTF-8 are no version, and neither is the empty text.
fn version(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap_or_default()
}

/// Go's `compareLine`: the first token that differs decides, and then
/// the number of tokens.
fn by_tokens(file: &FileSyntax, one: &Line, other: &Line) -> Ordering {
    words(file, one).cmp(words(file, other))
}

/// Go's `compareLineExclude`: lines of a path and a version compare by
/// the path and then by the version as a version.
fn by_exclude(file: &FileSyntax, one: &Line, other: &Line) -> Ordering {
    let pair = |line: &Line| {
        let mut words = words(file, line);
        let pair = [words.next()?, words.next()?];
        words.next().is_none().then_some(pair)
    };
    let (Some([path, low]), Some([other_path, other_low])) = (pair(one), pair(other)) else {
        return by_tokens(file, one, other);
    };
    let versions = || gosemver::compare(version(low), version(other_low));
    path.cmp(other_path).then_with(versions)
}

/// The lowest and the highest version of a line of a `retract` block:
/// `v1.0.0` or `[v1.0.0, v1.1.0]`. Another line has no versions.
fn interval<'file>(file: &'file FileSyntax, line: &Line) -> [&'file str; 2] {
    let words: Vec<&[u8]> = words(file, line).collect();
    match words.as_slice() {
        [single] => [version(single); 2],
        [b"[", low, b",", high, b"]"] => [version(low), version(high)],
        _ => [""; 2],
    }
}

/// Go's `compareLineRetract`: the higher interval first, by its lowest
/// version and then by its highest.
fn by_retract(file: &FileSyntax, one: &Line, other: &Line) -> Ordering {
    let ([low, high], [other_low, other_high]) = (interval(file, one), interval(file, other));
    let highs = || gosemver::compare(high, other_high);
    gosemver::compare(low, other_low).then_with(highs).reverse()
}

/// How the lines of `block` compare: an `exclude` block by versions when
/// `semantic` is set, a `retract` block always, the others by tokens.
fn order(file: &FileSyntax, block: &LineBlock, semantic: bool) -> Order {
    let verb = block
        .tokens
        .first()
        .map(|first| file.text(file.token(first)));
    match verb {
        Some(b"exclude") if semantic => Order::Exclude,
        Some(b"retract") => Order::Retract,
        _ => Order::Tokens,
    }
}

/// A line of a block, and which line of the block it was.
#[derive(Clone, Copy)]
struct Placed {
    was: usize,
    line: Line,
}

/// A block whose lines were not in order, with its lines in order.
struct Sorted {
    stmt: usize,
    lines: Vec<Placed>,
}

/// The lines of the statement `stmt` in order, when it is a block whose
/// lines are not in order yet. Lines that compare equal stay as they are.
fn in_order(file: &FileSyntax, stmt: usize, semantic: bool) -> Option<Sorted> {
    let Some(Stmt::Block(block)) = file.stmts.get(stmt) else {
        return None;
    };
    let compare = match order(file, block, semantic) {
        Order::Tokens => by_tokens,
        Order::Exclude => by_exclude,
        Order::Retract => by_retract,
    };
    if block
        .lines
        .is_sorted_by(|one, other| compare(file, one, other).is_le())
    {
        return None;
    }
    let placed = block.lines.iter().enumerate();
    let mut lines: Vec<Placed> = placed.map(|(was, &line)| Placed { was, line }).collect();
    lines.sort_by(|one, other| compare(file, &one.line, &other.line));
    Some(Sorted { stmt, lines })
}

/// Sorts the lines of every block of `file`, as the loop of Go's
/// `SortBlocks`. An `exclude` block is in the order of versions when
/// `semantic` is set, which is from Go 1.21 on, and in the order of its
/// tokens before. Returns where the lines went, when any moved.
pub fn sort(file: &mut FileSyntax, semantic: bool) -> Option<Moves> {
    let stmts = 0..file.stmts.len();
    let sorted: Vec<Sorted> = stmts
        .filter_map(|stmt| in_order(file, stmt, semantic))
        .collect();
    if sorted.is_empty() {
        return None;
    }
    let mut moves = Moves::none(file);
    for Sorted { stmt, lines } in sorted {
        for (to, one) in lines.iter().enumerate() {
            moves.set(LineId::in_block(stmt, one.was), LineId::in_block(stmt, to));
        }
        if let Some(Stmt::Block(block)) = file.stmts.get_mut(stmt) {
            block.lines = lines.into_iter().map(|one| one.line).collect();
        }
    }
    Some(moves)
}
