//! The highlights of control flow: the exits and results of a
//! function, and the branches of a loop and of a switch. gopls's
//! `highlightFuncControlFlow`, `highlightLoopControlFlow`,
//! `highlightSwitchFlow` and the rules for a `break` or `continue`.

use std::collections::HashSet;

use gosyntax::ast::{
    BlockStmt, BranchStmt, Decl, Expr, FieldList, FuncType, Id, Ident, Node, Pos, ReturnStmt, Stmt,
    StmtId, Tree,
};
use gosyntax::token::Token;

use super::{Kind, Look};
use crate::golang::find::inspect;

/// The `return` statement around a selection.
type Exit = Option<(StmtId, ReturnStmt)>;

/// The function around a selection.
struct Func {
    ty: FuncType,
    body: Option<Id<BlockStmt>>,
    /// The `return` statement around the selection, inside the
    /// function.
    exit: Exit,
}

/// The function that `node` is, if it is a declaration of one or a
/// function literal, with `exit` for its `return` statement.
fn func_of(tree: &Tree, node: Node, exit: Exit) -> Option<Func> {
    if let Node::Expr(x) = node
        && let Expr::FuncLit(lit) = x.kind()
    {
        let lit = tree.get(lit);
        let (ty, body) = (tree.get(lit.ty), Some(lit.body));
        return Some(Func { ty, body, exit });
    }
    if let Node::Decl(decl) = node
        && let Decl::Func(decl) = decl.kind()
    {
        let decl = tree.get(decl);
        let (ty, body) = (tree.get(decl.ty), decl.body);
        return Some(Func { ty, body, exit });
    }
    None
}

/// The function around the innermost node of `path` with the
/// `return` statement on the way to it, or nothing where gopls
/// highlights no exits: outside a function, in a key or a value of a
/// literal, and in an argument of a call.
fn func_around(tree: &Tree, path: &[Node]) -> Option<Func> {
    let mut exit = None;
    for (at, &node) in path.iter().enumerate().rev() {
        if matches!(node, Node::Expr(x) if matches!(x.kind(), Expr::KeyValue(_))) {
            return None;
        }
        if let Some(func) = func_of(tree, node, exit) {
            return Some(func);
        }
        if let Node::Stmt(stmt) = node
            && let Stmt::Return(found) = stmt.kind()
        {
            exit = Some((stmt, tree.get(found)));
        }
        let around = at.checked_sub(1).and_then(|around| path.get(around));
        if let (Some(Node::Expr(around)), Node::Expr(arg)) = (around, node)
            && let Expr::Call(call) = around.kind()
            && tree.list(tree.get(call).args).contains(&arg)
        {
            return None;
        }
    }
    None
}

/// The `return` statements of the function body `body`, or with
/// `places` their results at those places. The functions inside the
/// body keep theirs.
fn returns(tree: &Tree, body: Id<BlockStmt>, places: Option<&HashSet<usize>>) -> Vec<Node> {
    let mut found = Vec::new();
    inspect(tree, Node::Stmt(body.into()), |node| {
        if let Node::Decl(decl) = node {
            return !matches!(decl.kind(), Decl::Func(_));
        }
        if let Node::Expr(x) = node {
            return !matches!(x.kind(), Expr::FuncLit(_));
        }
        let Node::Stmt(stmt) = node else {
            return true;
        };
        let Stmt::Return(exit) = stmt.kind() else {
            return true;
        };
        let Some(places) = places else {
            found.push(node);
            return false;
        };
        let results = tree.list(tree.get(exit).results).iter().enumerate();
        let chosen = results.filter(|(at, _)| places.contains(at));
        found.extend(chosen.map(|(_, result)| Node::Expr(*result)));
        false
    });
    found
}

/// Highlights the exits of the function around the innermost node of
/// `path`, or the results at the place of the selection in the result
/// list and in every `return`: gopls's `highlightFuncControlFlow`.
pub(super) fn exits(look: &mut Look<'_>, path: &[Node]) {
    let tree = look.tree;
    let (Some(func), Some(&node)) = (func_around(tree, path), path.last()) else {
        return;
    };
    let pos = tree.pos(node);
    let within = |start: Pos, end: Pos| start <= pos && pos < end;
    let inside = |node: Node| within(tree.pos(node), tree.end(node));
    let results = func.ty.results;
    let in_results = results.is_some_and(|results| inside(results.into()));
    let func_end = func.ty.func_pos.plus(4);
    let on_exit = func.exit.is_some_and(|(exit, _)| node == Node::Stmt(exit));
    let all = on_exit || within(func.ty.func_pos, func_end);
    let mut places = HashSet::new();
    if all {
        look.marks.part(func.ty.func_pos, func_end, Kind::Text);
    } else if func.exit.is_none() && !in_results {
        return;
    } else {
        let returned = func.exit.map(|(_, exit)| tree.list(exit.results));
        let at = |results: &[_]| {
            results
                .iter()
                .position(|&result| inside(Node::Expr(result)))
        };
        places.extend(returned.and_then(at));
        result_fields(look, results, &mut places, &inside);
    }
    let Some(body) = func.body else {
        return;
    };
    for node in returns(tree, body, (!all).then_some(&places)) {
        look.node(node, Kind::Text);
    }
}

/// Highlights the name or the field of the result list `results` that
/// the selection is in or that has one of the `places`, and notes its
/// place.
fn result_fields<I: Fn(Node) -> bool>(
    look: &mut Look<'_>,
    results: Option<Id<FieldList>>,
    places: &mut HashSet<usize>,
    inside: &I,
) {
    let Some(results) = results else {
        return;
    };
    let tree = look.tree;
    let fields = tree.get(results).list;
    let mut first = 0;
    for at in 0..fields.len() {
        let field = fields.id(at);
        let names = tree.list(tree.get(field).names);
        for (offset, &name) in names.iter().enumerate() {
            let name = Node::Expr(name.into());
            if inside(name) || places.contains(&(first + offset)) {
                look.node(name, Kind::Text);
                places.insert(first + offset);
                return;
            }
        }
        // In a field but in none of its names, the whole field.
        if inside(field.into()) || places.contains(&first) {
            look.node(field, Kind::Text);
            places.insert(first);
            if inside(field.into()) {
                places.extend(first..first + names.len());
            }
            return;
        }
        first += names.len().max(1);
    }
}

/// The statement that `node` is, by its kind.
const fn kind_of(node: Node) -> Option<Stmt> {
    if let Node::Stmt(stmt) = node {
        Some(stmt.kind())
    } else {
        None
    }
}

/// The `break`, `continue`, `goto` or `fallthrough` that `node` is.
fn branch_of(tree: &Tree, node: Node) -> Option<(StmtId, BranchStmt)> {
    let Node::Stmt(found) = node else {
        return None;
    };
    let Stmt::Branch(branch) = found.kind() else {
        return None;
    };
    Some((found, tree.get(branch)))
}

/// Whether `node` is a loop.
const fn is_loop(node: Node) -> bool {
    matches!(kind_of(node), Some(Stmt::For(_) | Stmt::Range(_)))
}

/// Whether `node` is neither a loop, a switch nor a select: those
/// have branches of their own.
const fn shares_flow(node: Node) -> bool {
    let apart = matches!(
        kind_of(node),
        Some(Stmt::Switch(_) | Stmt::TypeSwitch(_) | Stmt::Select(_))
    );
    !is_loop(node) && !apart
}

/// The branches below the statement `stmt` that `wanted` picks, where
/// `enter` says which statements below it are looked into.
fn branches<E, P>(tree: &Tree, stmt: StmtId, enter: E, wanted: P) -> Vec<StmtId>
where
    E: Fn(Node) -> bool,
    P: Fn(BranchStmt) -> bool,
{
    let mut found = Vec::new();
    inspect(tree, Node::Stmt(stmt), |node| {
        if node != Node::Stmt(stmt) && !enter(node) {
            return false;
        }
        found.extend(
            branch_of(tree, node)
                .filter(|&(_, branch)| wanted(branch))
                .map(|(at, _)| at),
        );
        true
    });
    found
}

/// Highlights the keyword of the loop `stmt`, whose label is `label`,
/// and the branches that leave or repeat it: gopls's
/// `highlightLoopControlFlow`.
pub(super) fn looped(look: &mut Look<'_>, stmt: StmtId, label: Option<Id<Ident>>) {
    let tree = look.tree;
    let start = tree.pos(stmt);
    look.marks.part(start, start.plus(3), Kind::Text);
    let labelled = |branch: BranchStmt| look.goes_to(branch, label);
    // The branches of this loop, not those of a loop, a switch or a
    // select inside it.
    let own = |branch: BranchStmt| branch.label.is_none() || labelled(branch);
    let mut marked = branches(tree, stmt, shares_flow, own);
    // Every `continue` in the loop, also in its switches.
    let repeats = |branch: BranchStmt| branch.tok == Token::Continue;
    marked.extend(branches(tree, stmt, |node| !is_loop(node), repeats));
    if label.is_some() {
        // The branches with the label of this loop, in any loop
        // inside it.
        marked.extend(branches(tree, stmt, |_| true, labelled));
    }
    for found in marked {
        look.node(Node::Stmt(found), Kind::Text);
    }
}

/// Highlights the keyword of the switch `stmt`, whose label is
/// `label`, and the breaks that leave it: gopls's
/// `highlightSwitchFlow`.
pub(super) fn switched(look: &mut Look<'_>, stmt: StmtId, label: Option<Id<Ident>>) {
    let tree = look.tree;
    let start = tree.pos(stmt);
    look.marks.part(start, start.plus(6), Kind::Text);
    let breaks = |branch: BranchStmt| branch.tok == Token::Break;
    let labelled = |branch: BranchStmt| breaks(branch) && look.goes_to(branch, label);
    let own = |branch: BranchStmt| breaks(branch) && (branch.label.is_none() || labelled(branch));
    let mut marked = branches(tree, stmt, shares_flow, own);
    if label.is_some() {
        marked.extend(branches(tree, stmt, |_| true, labelled));
    }
    for found in marked {
        look.node(Node::Stmt(found), Kind::Text);
    }
}

/// Highlights what the `break` or `continue` statement `branch`, the
/// innermost node of `path`, leaves or repeats.
pub(super) fn branch(look: &mut Look<'_>, path: &[Node], branch: BranchStmt) {
    let stmts = path.iter().enumerate().rev();
    let around = stmts.filter_map(|(at, node)| {
        if let Node::Stmt(stmt) = node {
            Some((at, *stmt))
        } else {
            None
        }
    });
    let breaks = branch.tok == Token::Break;
    if !breaks && branch.tok != Token::Continue {
        return;
    }
    if let Some(label) = branch.label {
        return labelled(look, around.map(|(_, stmt)| stmt), label);
    }
    for (at, stmt) in around {
        let kind = stmt.kind();
        if matches!(kind, Stmt::For(_) | Stmt::Range(_)) {
            return looped(look, stmt, look.label_at(path, at));
        }
        if breaks && matches!(kind, Stmt::Switch(_) | Stmt::TypeSwitch(_)) {
            return switched(look, stmt, look.label_at(path, at));
        }
        // gopls highlights nothing for a break of a select.
        if breaks && matches!(kind, Stmt::Select(_)) {
            return;
        }
    }
}

/// Highlights the labelled loop or switch among the statements
/// `around`, innermost first, that a branch to `label` means: gopls's
/// `highlightLabeledFlow`.
fn labelled<A: Iterator<Item = StmtId>>(look: &mut Look<'_>, around: A, label: Id<Ident>) {
    let Some(target) = look.info.use_of(label) else {
        return;
    };
    for stmt in around {
        let Stmt::Labeled(labeled) = stmt.kind() else {
            continue;
        };
        let labeled = look.tree.get(labeled);
        if look.label_of(Some(labeled.label)) != Some(target) {
            continue;
        }
        let kind = labeled.stmt.kind();
        if matches!(kind, Stmt::For(_) | Stmt::Range(_)) {
            looped(look, labeled.stmt, Some(labeled.label));
        } else if matches!(kind, Stmt::Switch(_) | Stmt::TypeSwitch(_)) {
            switched(look, labeled.stmt, Some(labeled.label));
        }
        return;
    }
}
