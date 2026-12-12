//! Whether a statement ends the function: Go's `return.go`.

use gosyntax::ast::{
    BlockStmt, BranchStmt, CaseClause, ForStmt, Id, IfStmt, List, Stmt, StmtId, unparen,
};
use gosyntax::token::Token;

use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::resolve::ident_text;

/// The label of the statement that a `break` may name: Go's `label`
/// argument, which is empty for none.
type Label<'a> = Option<&'a str>;

/// Whether the statements `list` end the function: the last one that
/// is not empty does, with `label` if it has one. Go's
/// `isTerminatingList`.
pub fn is_terminating_list(check: &Checker<'_>, list: List<StmtId>, label: Label<'_>) -> bool {
    let list = check.tree().list(list);
    let ending = list
        .iter()
        .rev()
        .find(|s| !matches!(s.kind(), Stmt::Empty(_)));
    ending.is_some_and(|&s| is_terminating(check, s, label))
}

/// Whether the statement `s`, which has the label `label`, ends the
/// function: Go's `isTerminating`. A `return`, a call of `panic`,
/// `goto`, `fallthrough`, a block that ends in one, an `if` whose two
/// branches end, a switch with a default whose clauses all end and do
/// not break, and a `for` without a condition that does not break.
fn is_terminating(check: &Checker<'_>, s: StmtId, label: Label<'_>) -> bool {
    let tree = check.tree();
    match s.kind() {
        Stmt::Labeled(id) => {
            let labeled = tree.get(id);
            is_terminating(check, labeled.stmt, Some(ident_text(check, labeled.label)))
        }
        Stmt::Return(_) => true,
        Stmt::Expr(id) => {
            let x = unparen(tree, tree.get(id).x);
            matches!(kind(x), Built::Call(_)) && check.panics.contains(&(check.env.file, x))
        }
        Stmt::Branch(id) => {
            let branch: BranchStmt = tree.get(id);
            matches!(branch.tok, Token::Goto | Token::Fallthrough)
        }
        Stmt::Block(id) => is_terminating_list(check, tree.get(id).list, None),
        Stmt::If(id) => {
            let s: IfStmt = tree.get(id);
            s.els.is_some_and(|els| {
                is_terminating_list(check, tree.get(s.body).list, None)
                    && is_terminating(check, els, None)
            })
        }
        Stmt::Switch(id) => is_terminating_switch(check, tree.get(id).body, label),
        Stmt::TypeSwitch(id) => is_terminating_switch(check, tree.get(id).body, label),
        Stmt::Select(id) => is_terminating_select(check, tree.get(id).body, label),
        Stmt::For(id) => {
            let s: ForStmt = tree.get(id);
            s.cond.is_none() && !has_break(check, s.body.into(), label, true)
        }
        Stmt::Bad(_)
        | Stmt::Decl(_)
        | Stmt::Empty(_)
        | Stmt::Send(_)
        | Stmt::IncDec(_)
        | Stmt::Assign(_)
        | Stmt::Go(_)
        | Stmt::Defer(_)
        | Stmt::Case(_)
        | Stmt::Comm(_)
        | Stmt::Range(_) => false,
    }
}

/// Whether the `select` of the clauses `body`, which has the label
/// `label`, ends the function: every clause ends it and does not
/// break, so one without clauses does.
fn is_terminating_select(check: &Checker<'_>, body: Id<BlockStmt>, label: Label<'_>) -> bool {
    let tree = check.tree();
    tree.list(tree.get(body).list).iter().all(|s| {
        let Stmt::Comm(id) = s.kind() else {
            return false;
        };
        let body = tree.get(id).body;
        is_terminating_list(check, body, None) && !has_break_list(check, body, label, true)
    })
}

/// Whether the switch of the clauses `body`, which has the label
/// `label`, ends the function: it has a default, and every clause
/// ends it and does not break. Go's `isTerminatingSwitch`.
fn is_terminating_switch(check: &Checker<'_>, body: Id<BlockStmt>, label: Label<'_>) -> bool {
    let tree = check.tree();
    let mut default = false;
    for &s in tree.list(tree.get(body).list) {
        let Stmt::Case(id) = s.kind() else {
            return false;
        };
        let clause: CaseClause = tree.get(id);
        default |= clause.list.is_empty();
        if !is_terminating_list(check, clause.body, None)
            || has_break_list(check, clause.body, label, true)
        {
            return false;
        }
    }
    default
}

/// Whether the statement `s` breaks out of the statement of the label
/// `label`, or, as `implicit` says, out of the statement it is in with
/// a `break` without a label: Go's `hasBreak`. Inside a statement
/// that a `break` without a label leaves, only one that names `label`
/// counts.
fn has_break(check: &Checker<'_>, s: StmtId, label: Label<'_>, implicit: bool) -> bool {
    let tree = check.tree();
    let named =
        |body: Id<BlockStmt>| label.is_some() && has_break(check, body.into(), label, false);
    match s.kind() {
        Stmt::Labeled(id) => has_break(check, tree.get(id).stmt, label, implicit),
        Stmt::Branch(id) => {
            let branch: BranchStmt = tree.get(id);
            branch.tok == Token::Break
                && branch
                    .label
                    .map_or(implicit, |name| label == Some(ident_text(check, name)))
        }
        Stmt::Block(id) => has_break_list(check, tree.get(id).list, label, implicit),
        Stmt::If(id) => {
            let s: IfStmt = tree.get(id);
            has_break(check, s.body.into(), label, implicit)
                || s.els
                    .is_some_and(|els| has_break(check, els, label, implicit))
        }
        Stmt::Case(id) => has_break_list(check, tree.get(id).body, label, implicit),
        Stmt::Comm(id) => has_break_list(check, tree.get(id).body, label, implicit),
        Stmt::Switch(id) => named(tree.get(id).body),
        Stmt::TypeSwitch(id) => named(tree.get(id).body),
        Stmt::Select(id) => named(tree.get(id).body),
        Stmt::For(id) => named(tree.get(id).body),
        Stmt::Range(id) => named(tree.get(id).body),
        Stmt::Bad(_)
        | Stmt::Decl(_)
        | Stmt::Empty(_)
        | Stmt::Expr(_)
        | Stmt::Send(_)
        | Stmt::IncDec(_)
        | Stmt::Assign(_)
        | Stmt::Go(_)
        | Stmt::Defer(_)
        | Stmt::Return(_) => false,
    }
}

/// Whether one of the statements `list` breaks out: Go's
/// `hasBreakList`.
fn has_break_list(
    check: &Checker<'_>,
    list: List<StmtId>,
    label: Label<'_>,
    implicit: bool,
) -> bool {
    let tree = check.tree();
    tree.list(list)
        .iter()
        .any(|&s| has_break(check, s, label, implicit))
}
