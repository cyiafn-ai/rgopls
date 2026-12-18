//! The labels a `break`, `continue` or `goto` may name: gopls's
//! `labels.go`.

use gosyntax::ast::{BlockStmt, Expr, Id, LabeledStmt, Node, Stmt, StmtId};
use gosyntax::token::Token;

use super::super::find::inspect;
use super::Completer;
use super::candidate::{Candidate, Obj};
use super::collect::pow;
use super::deep::HIGH_SCORE;
use super::place::object_of;

/// The statement before the label at the place: gopls's `labelType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    /// `break`.
    Break,
    /// `continue`.
    Continue,
    /// `goto`.
    Goto,
}

/// The statement whose label is at the place, if any: gopls's
/// `wantLabelCompletion`.
pub(super) fn wants_labels(c: &Completer<'_>) -> Option<Branch> {
    let Some(Node::Expr(x)) = c.path.first() else {
        return None;
    };
    if !matches!(x.kind(), Expr::Ident(_)) {
        return None;
    }
    let Some(&Node::Stmt(stmt)) = c.path.get(1) else {
        return None;
    };
    let Stmt::Branch(id) = stmt.kind() else {
        return None;
    };
    let tok = c.tree().get(id).tok;
    if tok == Token::Break {
        Some(Branch::Break)
    } else if tok == Token::Continue {
        Some(Branch::Continue)
    } else if tok == Token::Goto {
        Some(Branch::Goto)
    } else {
        None
    }
}

/// Adds the labels `branch` may name: gopls's `labels`.
pub(super) fn labels(c: &mut Completer<'_>, branch: Branch) {
    let Some(func) = c.enclosing_func else {
        return;
    };
    if branch == Branch::Goto {
        if let Some(body) = func.body {
            goto_labels(c, body);
        }
        return;
    }
    let tree = c.tree();
    let path = c.path.clone();
    for (i, node) in path.into_iter().enumerate() {
        if let Node::Expr(x) = node
            && matches!(x.kind(), Expr::FuncLit(_))
        {
            return;
        }
        let Node::Stmt(stmt) = node else {
            continue;
        };
        let Stmt::Labeled(id) = stmt.kind() else {
            continue;
        };
        let inner = tree.get(id).stmt.kind();
        let fits = matches!(inner, Stmt::For(_) | Stmt::Range(_))
            || (branch == Branch::Break
                && matches!(
                    inner,
                    Stmt::Switch(_) | Stmt::Select(_) | Stmt::TypeSwitch(_)
                ));
        if fits {
            add_label(c, HIGH_SCORE * pow(0.99, i), id);
        }
    }
}

/// Adds the labels of the function body `body` that a `goto` at the
/// place may name: those outside blocks that do not hold the place.
fn goto_labels(c: &mut Completer<'_>, body: Id<BlockStmt>) {
    let mut found = Vec::new();
    let path = &c.path;
    inspect(c.tree(), Node::Stmt(StmtId::from(body)), |node| {
        let Node::Stmt(stmt) = node else {
            return true;
        };
        if matches!(stmt.kind(), Stmt::Block(_) | Stmt::Comm(_) | Stmt::Case(_)) {
            return path.contains(&node);
        }
        if let Stmt::Labeled(id) = stmt.kind() {
            found.push(id);
        }
        true
    });
    for id in found {
        add_label(c, HIGH_SCORE, id);
    }
}

/// Adds the label of `stmt` with `score`.
fn add_label(c: &mut Completer<'_>, score: f64, stmt: Id<LabeledStmt>) {
    let label = c.tree().get(stmt).label;
    if let Some(obj) = object_of(c, label) {
        c.deep.enqueue(Candidate::new(Obj::Real(obj), score, false));
    }
}
