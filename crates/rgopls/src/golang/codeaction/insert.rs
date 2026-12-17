//! Where the declaration of an extracted variable goes in a function
//! body: gopls's `stmtToInsertVarBefore` and `baseIfStmt`.

use gosyntax::ast::{Node, Pos, Stmt, StmtId, Tree};

/// Where a switch statement is, and its init statement.
type Header = (Pos, Option<StmtId>);

/// The position before which the declaration of a variable goes in a
/// function body, given the path to the node it must stay
/// before and whether a statement declares what the expression names:
/// gopls's `stmtToInsertVarBefore`.
pub(super) fn before<F: Fn(Option<StmtId>) -> bool>(
    tree: &Tree,
    path: &[Node],
    free: &F,
) -> Result<Pos, &'static str> {
    let at = path
        .iter()
        .rposition(|node| matches!(node, Node::Stmt(_)))
        .ok_or("no enclosing statement")?;
    let stmt = stmt_at(path, at).ok_or("no enclosing statement")?;
    if let Stmt::If(id) = stmt.kind() {
        if free(tree.get(id).init) {
            return Err("if statement's init has free variable");
        }
        return top_of_chain(tree, path, at, free);
    }
    if matches!(stmt.kind(), Stmt::Case(_))
        && let Some((pos, init)) = path
            .iter()
            .take(at)
            .rev()
            .find_map(|&node| switch_init(tree, node))
    {
        if free(init) {
            return Err("switch's init has free variable");
        }
        return Ok(pos);
    }
    let Some(up) = at.checked_sub(1) else {
        return Ok(tree.pos(stmt));
    };
    let Some(parent) = stmt_at(path, up) else {
        return Ok(tree.pos(stmt));
    };
    in_parent(tree, path, (up, parent, stmt), free)
}

/// The statement at `at` of `path`, if a statement is there.
fn stmt_at(path: &[Node], at: usize) -> Option<StmtId> {
    if let Some(&Node::Stmt(stmt)) = path.get(at) {
        Some(stmt)
    } else {
        None
    }
}

/// The rest of `stmtToInsertVarBefore`: where the declaration goes
/// for the statement `stmt` in `parent`, which is at `up` of `path`.
fn in_parent<F: Fn(Option<StmtId>) -> bool>(
    tree: &Tree,
    path: &[Node],
    (up, parent, stmt): (usize, StmtId, StmtId),
    free: &F,
) -> Result<Pos, &'static str> {
    if let Stmt::If(id) = parent.kind() {
        if free(tree.get(id).init) {
            return Err("if-statement's init has free variable");
        }
        return top_of_chain(tree, path, up, free);
    }
    if let Stmt::For(id) = parent.kind() {
        let for_stmt = tree.get(id);
        let header = for_stmt.init == Some(stmt) || for_stmt.post == Some(stmt);
        return Ok(tree.pos(if header { parent } else { stmt }));
    }
    if let Some((pos, init)) = switch_init(tree, Node::Stmt(parent)) {
        if free(init) {
            return Err("switch's init has free variable");
        }
        return Ok(pos);
    }
    Ok(tree.pos(stmt))
}

/// Where the switch or type switch `node` is, and its init statement.
fn switch_init(tree: &Tree, node: Node) -> Option<Header> {
    let Node::Stmt(stmt) = node else {
        return None;
    };
    let init = if let Stmt::Switch(id) = stmt.kind() {
        tree.get(id).init
    } else if let Stmt::TypeSwitch(id) = stmt.kind() {
        tree.get(id).init
    } else {
        return None;
    };
    Some((tree.pos(stmt), init))
}

/// Where the chain of `if` and `else if` starts that holds the `if`
/// statement at `at` of `path`: gopls's `baseIfStmt`.
fn top_of_chain<F: Fn(Option<StmtId>) -> bool>(
    tree: &Tree,
    path: &[Node],
    mut at: usize,
    free: &F,
) -> Result<Pos, &'static str> {
    while let (Some(&Node::Stmt(stmt)), Some(&Node::Stmt(parent))) =
        (path.get(at), at.checked_sub(1).and_then(|up| path.get(up)))
    {
        let Stmt::If(id) = parent.kind() else {
            break;
        };
        let parent_if = tree.get(id);
        if parent_if.els != Some(stmt) {
            break;
        }
        at -= 1;
        if free(parent_if.init) {
            return Err("else-if's init has free variable");
        }
    }
    path.get(at)
        .map(|&node| tree.pos(node))
        .ok_or("no enclosing statement")
}
