//! How the checker reports an error: Go's `errors.go`.

use gosyntax::ast::{Node, Pos};
use gotypes::ObjId;

use crate::checker::Checker;
use crate::code::Code;
use crate::operand::{NOT_UTF8, Operand};
use crate::typesets::settle;

/// An error of the checker: Go's `types.Error`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Where the error is, among the positions of the package.
    pub pos: Pos,
    /// Where the syntax that is wrong starts.
    pub start: Pos,
    /// Just after the syntax that is wrong.
    pub end: Pos,
    /// The message.
    pub msg: String,
    /// The kind of error.
    pub code: Code,
    /// Whether the package can be used all the same: an unused import
    /// is such an error.
    pub soft: bool,
}

/// Where an error is and how far the syntax it is about reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// Where the syntax starts.
    pub start: Pos,
    /// Where the error is.
    pub pos: Pos,
    /// Just after the syntax.
    pub end: Pos,
}

impl Span {
    /// The place `pos` alone.
    pub const fn at(pos: Pos) -> Self {
        Self {
            start: pos,
            pos,
            end: pos,
        }
    }
}

/// The messages that say an operand or a type is invalid follow an
/// error that was reported: Go drops them after the first error.
const FOLLOW_ONS: [&str; 2] = ["invalid operand", "invalid type"];

/// The reach of the node `node` of the file being checked.
pub fn span<N: Into<Node>>(check: &Checker<'_>, node: N) -> Span {
    let (tree, file, node) = (check.tree(), check.env.file, node.into());
    let start = check.files.lift(file, tree.pos(node));
    Span {
        start,
        pos: start,
        end: check.files.lift(file, tree.end(node)),
    }
}

/// The reach of the expression of `x`, or no place for an operand
/// without one.
pub fn span_of(check: &Checker<'_>, x: &Operand) -> Span {
    if let Some((stand_in, pos)) = x.stand_in {
        // Go's name for the operand starts where its expression does.
        let len = u32::try_from(stand_in.text().len()).unwrap_or(0);
        return Span {
            end: pos.plus(len),
            ..Span::at(pos)
        };
    }
    x.expr.map_or(Span::at(Pos::NONE), |expr| span(check, expr))
}

/// The place `pos` of the file being checked.
pub fn at(check: &Checker<'_>, pos: Pos) -> Span {
    Span::at(check.files.lift(check.env.file, pos))
}

/// The place `pos` inside the node `x`: Go's `inNode`.
pub fn within<N: Into<Node>>(check: &Checker<'_>, x: N, pos: Pos) -> Span {
    Span {
        pos: check.files.lift(check.env.file, pos),
        ..span(check, x)
    }
}

/// Where the object `obj` is declared.
pub fn at_obj(check: &Checker<'_>, obj: ObjId) -> Span {
    Span::at(
        check
            .store
            .objects
            .get(obj)
            .map_or(Pos::NONE, |obj| obj.pos),
    )
}

/// Reports the error `msg` of the kind `code` at `at`.
pub fn error(check: &mut Checker<'_>, at: Span, code: Code, msg: String) {
    report(check, code, false, &[(at, msg)]);
}

/// Reports an error that leaves the package usable.
pub fn soft_error(check: &mut Checker<'_>, at: Span, code: Code, msg: String) {
    report(check, code, true, &[(at, msg)]);
}

/// Reports an error of several parts, as Go's `error_.report`:
/// the first part is the error and the others say more, each at
/// its own place.
pub fn report(check: &mut Checker<'_>, code: Code, soft: bool, parts: &[(Span, String)]) {
    settle(check);
    let Some((first, more)) = parts.split_first() else {
        return;
    };
    let follows = |word: &&str| first.1.find(*word).is_some_and(|at| at > 0);
    if !check.errors.is_empty() && FOLLOW_ONS.iter().any(follows) {
        return;
    }
    if more.iter().any(|(at, _)| at.pos.is_valid()) {
        for (index, (at, msg)) in parts.iter().enumerate() {
            handle(check, index, *at, (code, soft), msg.clone());
        }
    } else {
        let msg = parts.iter().map(|(_, msg)| &**msg).collect::<Vec<_>>();
        handle(check, 0, first.0, (code, soft), msg.join("\n\t"));
    }
}

/// Adds one error to the list, as Go's `handleError`: every part of
/// an error in an inherited initialization expression is at the
/// constant that inherits it, and the first part of an error about
/// the tree says so.
fn handle(
    check: &mut Checker<'_>,
    index: usize,
    at: Span,
    (code, soft): (Code, bool),
    msg: String,
) {
    let msg = if index != 0 {
        format!("\t{msg}")
    } else if code == Code::InvalidSyntaxTree {
        format!("invalid syntax tree: {msg}")
    } else {
        msg
    };
    let at = check.env.errpos.map_or(at, Span::at);
    check.errors.push(Error {
        pos: at.pos,
        start: at.start,
        end: at.end,
        msg: strip_annotations(msg, check.not_utf8.get()),
        code,
        soft,
    });
}

/// The message `msg` as Go reports it: without the subscript digits
/// that Go writes after the names of type parameters to tell them
/// apart, also where the source wrote them, as Go's
/// `stripAnnotations`, and with U+FFFD for each byte of the source
/// that is no UTF-8, of which the message has some if `marked`.
///
/// Go keeps the message as it is unless the stripped one is shorter,
/// and in the stripped one each byte that is no UTF-8 has become a
/// character of three bytes.
fn strip_annotations(msg: String, marked: bool) -> String {
    // Nearly every message has neither: a subscript digit starts
    // with the byte that is looked for first.
    if !marked && !msg.as_bytes().contains(&0xE2) {
        return msg;
    }
    let subscript = |c: char| ('\u{2080}'..='\u{2089}').contains(&c);
    let subscripts = msg.chars().filter(|&c| subscript(c)).count();
    let not_utf8 = if marked {
        msg.matches(NOT_UTF8).count()
    } else {
        0
    };
    if subscripts == 0 && not_utf8 == 0 {
        return msg;
    }
    let strip = 3 * subscripts > 2 * not_utf8;
    let kept = msg.chars().filter(|&c| !(strip && subscript(c)));
    let shown = |c| {
        if marked && c == NOT_UTF8 {
            char::REPLACEMENT_CHARACTER
        } else {
            c
        }
    };
    kept.map(shown).collect()
}
