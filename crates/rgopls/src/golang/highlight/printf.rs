//! The highlights of a call with a format string: each directive of
//! the format with the argument it formats. gopls's `highlightPrintf`.

use gosyntax::ast::{BasicLit, CallExpr, Expr, Node, Pos};
use gosyntax::literal::{unquote_bytes, unquote_first};
use gosyntax::token::Token;
use gotypes::Type;

use super::{Kind, Look};
use crate::golang::fmtstr::{Span, parse};

/// The length of the UTF-8 encoding of `rune`, as Go's `utf8.RuneLen`
/// gives it for a value of `strconv.UnquoteChar`.
const fn rune_len(rune: u32) -> usize {
    match rune {
        0..=0x7F => 1,
        0x80..=0x7FF => 2,
        0x800..=0xFFFF => 3,
        _ => 4,
    }
}

/// Where byte `target` of the value of the string literal `lit` is in
/// the file, where `raw` is the literal as Go's `BasicLit.Value` has
/// it: Go's `astutil.PosInStringLiteral`.
///
/// Like Go it reads a raw string as if it had escapes: a backslash
/// there with no escape of Go after it ends the walk one byte on.
fn place(lit: BasicLit, raw: &[u8], target: usize) -> Pos {
    let width = lit.end.offset().saturating_sub(lit.pos.offset());
    // A raw string that had carriage returns has lost them.
    let lost = width > raw.len();
    let quote = raw.first().copied().unwrap_or(b'"');
    let mut inner = raw.get(1..raw.len().saturating_sub(1)).unwrap_or_default();
    let (mut at, mut pos) = (0, lit.pos.plus(1));
    while !inner.is_empty() {
        let (rune, length) = unquote_first(inner, quote).unwrap_or((0, inner.len()));
        let line_end = lost && rune == u32::from(b'\n');
        let step = length + usize::from(line_end);
        let next_pos = pos.plus(u32::try_from(step).unwrap_or(u32::MAX));
        let next = at + rune_len(rune);
        if next_pos > lit.end || next > target {
            break;
        }
        inner = inner.get(length..).unwrap_or_default();
        (at, pos) = (next, next_pos);
    }
    pos
}

/// A call with a format: the format as the literal and its value, and
/// where the literal is among the arguments.
pub(super) struct Formatted {
    call: CallExpr,
    lit: BasicLit,
    at: usize,
}

/// The format of `call`, when it calls a variadic function and a
/// string literal is its last argument before the variadic ones:
/// gopls's `formatStringAndIndex`.
pub(super) fn formatted(look: &Look<'_>, call: CallExpr) -> Option<Formatted> {
    let types = &look.store.types;
    let typ = look.info.type_of(call.fun)?.typ;
    let Type::Signature(signature) = types.get(typ) else {
        return None;
    };
    let signature = types.signature(signature);
    let params = types.get(signature.params.filter(|_| signature.variadic)?);
    let Type::Tuple(params) = params else {
        return None;
    };
    let at = params.len().checked_sub(2)?;
    let Expr::BasicLit(lit) = look.tree.list(call.args).get(at)?.kind() else {
        return None;
    };
    let lit = look.tree.get(lit);
    (lit.kind == Token::String).then_some(Formatted { call, lit, at })
}

/// A part of a format and the argument of the call that goes with it.
type Pair = (Span, usize);

/// The parts of `format`, which is argument `at` of its call, that go
/// with an argument each, in gopls's order: for each directive its
/// width and its precision where a `*` stands for them, then the
/// directive itself unless its verb is `%`. With a `*` in it the verb
/// keeps only its own part, since the `*` has one.
fn pairs(format: &[u8], at: usize) -> Option<Vec<Pair>> {
    let mut pairs = Vec::new();
    for op in parse(format, at)? {
        let starred = [op.width, op.prec].into_iter().flatten();
        pairs.extend(starred.clone().map(|size| (size.span, size.arg)));
        let whole = starred.count() == 0;
        if !op.percent {
            pairs.push((if whole { op.span } else { op.verb }, op.arg));
        }
    }
    Some(pairs)
}

/// Highlights the directives of the format of `found` and their
/// arguments, where the selection from `start` up to `end` is in one
/// of the two: gopls's `highlightPrintf`.
pub(super) fn printf(look: &mut Look<'_>, found: &Formatted, start: Pos, end: Pos) {
    let raw = found.lit.value(look.src);
    let Ok(format) = unquote_bytes(&raw) else {
        return;
    };
    let pairs = pairs(&format, found.at).filter(|_| format.contains(&b'%'));
    let args = look.tree.list(found.call.args);
    // The argument of the last pair that the selection is in. Go
    // starts with argument 0, which no directive has.
    let mut lit = 0;
    let mut seen: Vec<(Pos, Pos, usize)> = Vec::new();
    for (span, arg) in pairs.into_iter().flatten() {
        let from = place(found.lit, &raw, span.start);
        let to = place(found.lit, &raw, span.end);
        match seen.iter_mut().find(|one| (one.0, one.1) == (from, to)) {
            Some(one) => one.2 = arg,
            None => seen.push((from, to, arg)),
        }
        // At the end of a part the cursor belongs to the next one; a
        // selection that is not empty has no such doubt.
        let before_end = if start == end { end < to } else { end <= to };
        let operand = args.get(arg).map(|&operand| Node::Expr(operand));
        let holds =
            |operand: Node| look.tree.pos(operand) <= start && end <= look.tree.end(operand);
        if !(operand.is_some_and(holds) || from <= start && before_end) {
            continue;
        }
        look.marks.part(from, to, Kind::Write);
        if let Some(operand) = operand {
            lit = arg;
            look.node(operand, Kind::Read);
        }
    }
    // The other directives of the same argument, as in `%[1]d %[1]x`.
    for (from, to, arg) in seen {
        if arg == lit {
            look.marks.part(from, to, Kind::Write);
        }
    }
}
