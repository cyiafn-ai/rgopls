//! Whole statements offered beside the names: gopls's `statements.go`.

use gosyntax::ast::{AssignStmt, ExprId, Id, Node, Stmt, StmtId};
use gotypes::identical;

use super::deep::HIGH_SCORE;
use super::place::{expr_at, type_of};
use super::snippet::Builder;
use super::types::is_slice;
use super::{Completer, Item, Kind, Switches};

/// gopls offers to check an error or return zero values.
const STATEMENTS: &str =
    "rgopls: completion of error checks and return statements is not built yet";

/// Adds the statements that fit the place: gopls's
/// `addStatementCandidates`.
pub(super) fn add_statement_candidates(c: &mut Completer<'_>) {
    err_check(c);
    assign_append(c);
    return_zero_values(c);
}

/// Notes that gopls offers `if err != nil { ... }` after an
/// assignment of an error: gopls's `addErrCheck`.
fn err_check(c: &mut Completer<'_>) {
    if c.path.len() < 2 || !c.opts.has(Switches::PLACEHOLDERS) {
        return;
    }
    let Some(func) = c.enclosing_func else {
        return;
    };
    let error = c.store.universe.error;
    let returns_error = c
        .store
        .types
        .vars(func.sig.results)
        .last()
        .is_some_and(|&last| {
            c.store
                .objects
                .get(last)
                .and_then(|o| o.typ)
                .is_some_and(|typ| identical(c.store, typ, error))
        });
    let imports_testing = c.store.packages.get(c.pkg).is_some_and(|package| {
        package
            .imports
            .iter()
            .any(|&pkg| gotypes::path(c.store, pkg) == "testing")
    });
    if !returns_error && !imports_testing {
        return;
    }
    let tree = c.tree();
    let Some(prev) = prev_stmt(c) else {
        return;
    };
    let Stmt::Assign(assign) = prev.kind() else {
        return;
    };
    let Some(&last) = tree.list(tree.get(assign).lhs).last() else {
        return;
    };
    if type_of(c, last).is_some_and(|typ| identical(c.store, typ, error)) {
        c.refuse(STATEMENTS);
    }
}

/// The last statement of the block around the place that ends
/// before it: gopls's `prevStmt`.
fn prev_stmt(c: &Completer<'_>) -> Option<StmtId> {
    let tree = c.tree();
    let list = c.path.iter().find_map(|&node| {
        let Node::Stmt(stmt) = node else {
            return None;
        };
        let kind = stmt.kind();
        if let Stmt::Block(id) = kind {
            Some(tree.list(tree.get(id).list))
        } else if let Stmt::Comm(id) = kind {
            Some(tree.list(tree.get(id).body))
        } else if let Stmt::Case(id) = kind {
            Some(tree.list(tree.get(id).body))
        } else {
            None
        }
    })?;
    list.iter()
        .rev()
        .find(|&&stmt| tree.end(Node::Stmt(stmt)) < c.pos)
        .copied()
}

/// Notes that gopls offers `return` with zero values: gopls's
/// `addReturnZeroValues`.
fn return_zero_values(c: &mut Completer<'_>) {
    if c.path.len() < 2 || !c.opts.has(Switches::PLACEHOLDERS) {
        return;
    }
    let Some(func) = c.enclosing_func else {
        return;
    };
    if c.store.types.vars(func.sig.results).is_empty() {
        return;
    }
    let at_return = matches!(c.path.first(), Some(Node::Stmt(s)) if matches!(s.kind(), Stmt::Return(_)))
        || matches!(c.path.first(), Some(Node::Expr(x)) if matches!(x.kind(), gosyntax::ast::Expr::Ident(_)));
    if at_return && c.matcher.score("return") > 0.0 {
        c.refuse(STATEMENTS);
    }
}

/// The text of the slice the assignment `id` assigns to at the place,
/// where `x = append(x, )` fits there.
fn appended_slice(c: &mut Completer<'_>, id: Id<AssignStmt>) -> Option<String> {
    let tree = c.tree();
    if c.matcher.score("append") <= 0.0 {
        return None;
    }
    let assign = tree.get(id);
    let (lhs, rhs) = (tree.list(assign.lhs), tree.list(assign.rhs));
    let at = expr_at(c, rhs, c.pos);
    if at == rhs.len() || at + 1 > lhs.len() {
        return None;
    }
    let &target = lhs.get(at)?;
    let typ = type_of(c, target)?;
    if !is_slice(c.store, typ) {
        return None;
    }
    Some(node_text(c, target))
}

/// The text of the slice that `append` adds to at the place, and
/// whether the label also needs the variable it is assigned to.
fn append_target(c: &mut Completer<'_>) -> Option<(String, bool)> {
    let tree = c.tree();
    match *c.path.get(1)? {
        Node::Stmt(stmt) => {
            if let Stmt::Assign(id) = stmt.kind() {
                return appended_slice(c, id).map(|text| (text, false));
            }
            matches!(stmt.kind(), Stmt::Expr(_)).then(|| (String::new(), true))
        }
        Node::Expr(x) => {
            let gosyntax::ast::Expr::Selector(sel) = x.kind() else {
                return None;
            };
            if !matches!(c.path.get(2), Some(Node::Stmt(s)) if matches!(s.kind(), Stmt::Expr(_))) {
                return None;
            }
            let mut slice = node_text(c, tree.get(sel).x);
            slice.push('.');
            Some((slice, true))
        }
        Node::Spec(_)
        | Node::Decl(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::File => None,
    }
}

/// Adds `x = append(x, )` where it fits: gopls's
/// `addAssignAppend`.
fn assign_append(c: &mut Completer<'_>) {
    if c.path.len() < 3 {
        return;
    }
    let Some(Node::Expr(first)) = c.path.first() else {
        return;
    };
    if !matches!(first.kind(), gosyntax::ast::Expr::Ident(_)) {
        return;
    }
    let Some((mut slice, needs_lhs)) = append_target(c) else {
        return;
    };
    let mut label = String::new();
    let mut snip = Builder::default();
    let mut score = HIGH_SCORE;
    if needs_lhs {
        let Some(best) = top_candidate(c) else {
            return;
        };
        if !best.is_slice {
            return;
        }
        score = best.score - 0.01;
        slice.push_str(&best.label);
        label = format!("{} = ", best.label);
        snip.text(&label);
    }
    snip.text(&format!("append({slice}, "));
    snip.placeholder("");
    snip.text(")");
    let label = format!("{label}append({slice}, )");
    let mut item = Item::plain(label, String::new(), Kind::Function, score);
    item.snippet = Some(snip.finish());
    c.items.push(item);
}

/// The item with the best score, if no other has it: gopls's
/// `topCandidate`.
fn top_candidate<'c>(c: &'c Completer<'_>) -> Option<&'c Item> {
    let mut best: Option<&Item> = None;
    let mut second: Option<&Item> = None;
    for item in &c.items {
        if best.is_none_or(|b| item.score > b.score) {
            best = Some(item);
        } else if second.is_none_or(|s| item.score > s.score) {
            second = Some(item);
        }
    }
    if let (Some(b), Some(s)) = (best, second)
        && s.score.partial_cmp(&b.score) == Some(std::cmp::Ordering::Equal)
    {
        return None;
    }
    best
}

/// The text of the expression `x` as Go's printer writes it:
/// gopls's `FormatNode`.
fn node_text(c: &Completer<'_>, x: ExprId) -> String {
    gofmt::print_expr(gofmt::Config::DEFAULT, c.file.source(), x)
        .map_or_default(|text| String::from_utf8_lossy(&text).into_owned())
}
