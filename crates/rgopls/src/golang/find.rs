//! The innermost node that holds a part of a file, and walks of a tree.
//!
//! The first is `Cursor.FindByPos` of
//! `golang.org/x/tools/go/ast/inspector`, which gopls asks through
//! `astutil.Select`. With it the walk over a tree that `ast.Inspect`
//! makes, and the function that a node is.

use gosyntax::ast::{BlockStmt, Decl, Expr, FuncType, Id, Node, Pos, Tree, children};

/// A node whose children are being looked at.
struct Open {
    /// How many children were listed before its own.
    first: usize,
    /// Whether it is the innermost node so far that holds the part.
    holds: bool,
}

/// The nodes from the file down to the innermost one that holds the
/// text from `start` up to `end` of a file of `len` bytes.
///
/// That is the node `n` with `n.Pos() <= start && end <= n.End()`
/// that Go finds, with the nodes around it. Empty when the part is
/// not in the file. The file is from its first byte to its last. The nodes are looked
/// at in the order of `ast.Walk`, and the search ends at the first
/// one that starts after `start`. Once a node holds the part, only
/// the nodes below it are looked at, so an empty part between two
/// nodes that touch is of the first.
#[must_use]
pub fn innermost(tree: &Tree, len: usize, start: Pos, end: Pos) -> Vec<Node> {
    let file_end = Pos::at(u32::try_from(len).unwrap_or(u32::MAX));
    let mut best = Vec::new();
    if file_end < start {
        return best;
    }
    let mut path = vec![Node::File];
    let mut open = vec![Open {
        first: 0,
        holds: end <= file_end,
    }];
    if end <= file_end {
        best.clone_from(&path);
    }
    let mut listed = Vec::new();
    children(tree, Node::File, &mut listed);
    listed.reverse();
    while let Some(top) = open.last() {
        if listed.len() <= top.first {
            // Every child was looked at. What is beside a node that
            // holds the part is not looked at.
            if top.holds {
                return best;
            }
            open.pop();
            path.pop();
            continue;
        }
        let Some(node) = listed.pop() else {
            return best;
        };
        if tree.pos(node) > start {
            return best;
        }
        let node_end = tree.end(node);
        let holds = end <= node_end;
        if !holds && node_end < start {
            continue;
        }
        path.push(node);
        if holds {
            best.clone_from(&path);
        }
        let first = listed.len();
        open.push(Open { first, holds });
        children(tree, node, &mut listed);
        listed.get_mut(first..).unwrap_or_default().reverse();
    }
    best
}

/// Shows `visit` the node `root` of `tree` and the nodes below it, a
/// node before the nodes it holds, which are left out when `visit`
/// answers false: Go's `ast.Inspect`.
pub fn inspect<V: FnMut(Node) -> bool>(tree: &Tree, root: Node, mut visit: V) {
    let mut ahead = vec![root];
    while let Some(node) = ahead.pop() {
        if visit(node) {
            let first = ahead.len();
            children(tree, node, &mut ahead);
            ahead.get_mut(first..).unwrap_or_default().reverse();
        }
    }
}

/// The type of a function and its body, which a declaration may lack.
pub type Function = (FuncType, Option<Id<BlockStmt>>);

/// The type and the body of the function that `node` is: a
/// declaration of one, which may have no body, or a function literal.
#[must_use]
pub fn function(tree: &Tree, node: Node) -> Option<Function> {
    if let Node::Expr(x) = node
        && let Expr::FuncLit(lit) = x.kind()
    {
        let lit = tree.get(lit);
        return Some((tree.get(lit.ty), Some(lit.body)));
    }
    if let Node::Decl(decl) = node
        && let Decl::Func(decl) = decl.kind()
    {
        let decl = tree.get(decl);
        return Some((tree.get(decl.ty), decl.body));
    }
    None
}

/// The path to the node that holds a selection, and the first and the
/// last node wholly in the selection, if any.
pub type Selected = (Vec<Node>, Option<(Node, Node)>);

/// What x/tools' `astutil.Select` finds for the text from `start` up
/// to `end` of a file of `len` bytes.
///
/// That is the path of [`innermost`], and of the nodes below its last
/// node that lie wholly in the part, the first in the order of
/// `ast.Inspect` and the one that ends last, if there is any.
#[must_use]
pub fn select(tree: &Tree, len: usize, start: Pos, end: Pos) -> Selected {
    let path = innermost(tree, len, start, end);
    let Some(&enclosing) = path.last() else {
        return (path, None);
    };
    let mut ends: Option<(Node, Node)> = None;
    inspect(tree, enclosing, |node| {
        if start <= tree.pos(node) && tree.end(node) <= end {
            ends = Some(match ends {
                None => (node, node),
                Some((first, last)) if tree.end(node) > tree.end(last) => (first, node),
                Some(found) => found,
            });
        }
        true
    });
    (path, ends)
}
