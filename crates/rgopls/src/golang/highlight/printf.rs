//! The highlights of a call with a format string: each directive of
//! the format with the argument it formats. gopls's `highlightPrintf`.

use gosyntax::ast::{Node, Pos};
use gosyntax::literal::unquote_bytes;

use super::{Kind, Look};
use crate::golang::fmtstr::{Formatted, Span, parse, place};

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
