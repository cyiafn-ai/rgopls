//! Whether a statement ends the function: Go's `return.go`, without
//! labels.

use gosyntax::ast::{
    BlockStmt, BranchStmt, CaseClause, ForStmt, IfStmt, List, Stmt, StmtId, unparen,
};
use gosyntax::token::Token;

use crate::built::{Built, Straight, kind, straight};
use crate::checker::Checker;

/// Whether the statements `list` end the function: the last one that
/// is not empty does. Go's `isTerminatingList`.
pub fn is_terminating_list(check: &Checker<'_>, list: List<StmtId>) -> bool {
    let list = check.tree().list(list);
    let ending = list
        .iter()
        .rev()
        .find(|s| !matches!(s.kind(), Stmt::Empty(_)));
    ending.is_some_and(|&s| is_terminating(check, s))
}

/// Whether the statement `s` ends the function: Go's `isTerminating`.
/// A `return`, a call of `panic`, `fallthrough`, a block that ends in
/// one, an `if` whose two branches end, a switch with a default whose
/// clauses all end and do not break, and a `for` without a condition
/// that does not break.
fn is_terminating(check: &Checker<'_>, s: StmtId) -> bool {
    let tree = check.tree();
    match straight(s) {
        Straight::Return(_) => true,
        Straight::Expr(id) => {
            let x = unparen(tree, tree.get(id).x);
            matches!(kind(x), Built::Call(_)) && check.panics.contains(&(check.env.file, x))
        }
        Straight::Branch(id) => {
            let branch: BranchStmt = tree.get(id);
            matches!(branch.tok, Token::Goto | Token::Fallthrough)
        }
        Straight::Block(id) => is_terminating_list(check, tree.get(id).list),
        Straight::If(id) => {
            let s: IfStmt = tree.get(id);
            s.els.is_some_and(|els| {
                is_terminating_list(check, tree.get(s.body).list) && is_terminating(check, els)
            })
        }
        Straight::Switch(id) => is_terminating_switch(check, tree.get(id).body),
        Straight::For(id) => {
            let s: ForStmt = tree.get(id);
            s.cond.is_none() && !has_break(check, s.body.into(), true)
        }
        Straight::Nothing
        | Straight::Decl(_)
        | Straight::Send(_)
        | Straight::IncDec(_)
        | Straight::Assign(_)
        | Straight::Go(_)
        | Straight::Defer(_)
        | Straight::Other => false,
    }
}

/// Whether the switch of the clauses `body` ends the function: it
/// has a default, and every clause ends it and does not break. Go's
/// `isTerminatingSwitch`.
fn is_terminating_switch(check: &Checker<'_>, body: gosyntax::ast::Id<BlockStmt>) -> bool {
    let tree = check.tree();
    let mut default = false;
    for &s in tree.list(tree.get(body).list) {
        let Stmt::Case(id) = s.kind() else {
            return false;
        };
        let clause: CaseClause = tree.get(id);
        default |= clause.list.is_empty();
        if !is_terminating_list(check, clause.body) || has_break_list(check, clause.body, true) {
            return false;
        }
    }
    default
}

/// Whether the statement `s` breaks out of the statement it is in,
/// as `implicit` says a `break` without a label does: Go's
/// `hasBreak`. A `break` in a statement inside that it breaks out of
/// does not count.
fn has_break(check: &Checker<'_>, s: StmtId, implicit: bool) -> bool {
    // Only a branch, a block and an if lead to a break: any other
    // statement that holds one is where it breaks to.
    let tree = check.tree();
    let kind = straight(s);
    if let Straight::Branch(id) = kind {
        let branch: BranchStmt = tree.get(id);
        branch.tok == Token::Break && branch.label.is_none() && implicit
    } else if let Straight::Block(id) = kind {
        has_break_list(check, tree.get(id).list, implicit)
    } else if let Straight::If(id) = kind {
        let s: IfStmt = tree.get(id);
        has_break(check, s.body.into(), implicit)
            || s.els.is_some_and(|els| has_break(check, els, implicit))
    } else {
        false
    }
}

/// Whether one of the statements `list` breaks out: Go's
/// `hasBreakList`.
fn has_break_list(check: &Checker<'_>, list: List<StmtId>, implicit: bool) -> bool {
    let tree = check.tree();
    tree.list(list)
        .iter()
        .any(|&s| has_break(check, s, implicit))
}
