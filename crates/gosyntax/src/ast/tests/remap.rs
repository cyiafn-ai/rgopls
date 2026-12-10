//! Tests of `graft` and `replace`.

use super::super::{
    BlockStmt, Decl, Expr, Id, Ident, ImportSpec, Node, Pos, Stmt, StmtId, Tree, children, go_name,
    graft, replace,
};
use crate::parser::{Mode, parse_file};

/// The body of the first function of `tree`.
fn block(tree: &Tree) -> Id<BlockStmt> {
    let mut decls = tree.list(tree.file().decls).iter();
    let func = decls.find_map(|decl| match decl.kind() {
        Decl::Func(func) => Some(func),
        Decl::Bad(_) | Decl::Gen(_) => None,
    });
    let func = func.unwrap_or_else(|| panic!("no function"));
    tree.get(func).body.unwrap_or_default()
}

/// The statements of the body of the first function of `tree`.
fn body(tree: &Tree) -> Vec<StmtId> {
    tree.list(tree.get(block(tree)).list).to_vec()
}

/// Every node `root` holds, from `root` down, as its Go type and its
/// offsets.
fn dump(tree: &Tree, root: Node) -> Vec<String> {
    let (mut next, mut inner, mut out) = (vec![root], Vec::new(), Vec::new());
    while let Some(node) = next.pop() {
        let (pos, end) = (tree.pos(node).offset(), tree.end(node).offset());
        out.push(format!("{} {pos}-{end}", go_name(tree, node)));
        children(tree, node, &mut inner);
        while let Some(last) = inner.pop() {
            next.push(last);
        }
    }
    out
}

/// A function body of two statements, and a statement parsed on its own
/// in a file that also imports a package.
fn trees() -> (Tree, Tree, StmtId) {
    let into = parse_file(b"package p\nfunc f() { a; b }", Mode::NONE).tree;
    let from = parse_file(b"package fake;import \"z\";func _(){x.y(1)}", Mode::NONE).tree;
    let root = body(&from)[0];
    (into, from, root)
}

#[test]
fn a_graft_adds_a_statement_with_its_positions_moved() {
    let (mut into, from, root) = trees();
    let grafted = graft(&mut into, &from, root, |pos| pos.minus(20));
    let grafted = grafted.unwrap_or_else(|| panic!("no room"));
    let moved: Vec<String> = dump(&from, root.into())
        .iter()
        .map(|line| {
            let (name, span) = line.split_once(' ').unwrap_or_default();
            let (pos, end) = span.split_once('-').unwrap_or_default();
            let at = |text: &str| text.parse::<usize>().unwrap_or_default() - 20;
            format!("{name} {}-{}", at(pos), at(end))
        })
        .collect();
    assert_eq!(dump(&into, grafted.into()), moved);
    assert_eq!(dump(&into, grafted.into())[0], "ExprStmt 13-19");
    // The file keeps its own imports, which are none.
    assert_eq!(into.all::<ImportSpec>(), []);
    assert_eq!(body(&into).len(), 2);
}

#[test]
fn replace_swaps_a_child_where_a_node_of_its_kind_can_be() {
    let (mut into, from, root) = trees();
    let grafted = graft(&mut into, &from, root, |pos| pos).unwrap_or_else(|| panic!("no room"));
    let [_, second] = body(&into)[..] else {
        panic!("not two statements");
    };
    let parent = Node::from(StmtId::from(block(&into)));
    assert!(replace(&mut into, parent, second.into(), grafted.into()));
    assert_eq!(body(&into)[1], grafted);
    // `second` is no longer there to be replaced.
    assert!(!replace(&mut into, parent, second.into(), grafted.into()));
    let Stmt::Expr(stmt) = grafted.kind() else {
        panic!("not an expression statement");
    };
    let Expr::Call(call) = into.get(stmt).x.kind() else {
        panic!("not a call");
    };
    let Expr::Selector(selector) = into.get(call).fun.kind() else {
        panic!("not a selector");
    };
    let sel = into.get(selector).sel;
    // A statement cannot be the name a selector selects; a name can.
    assert!(!replace(
        &mut into,
        selector.into(),
        sel.into(),
        grafted.into()
    ));
    let name = into.push(Ident {
        pos: Pos::at(1),
        len: 0,
    });
    assert!(replace(&mut into, selector.into(), sel.into(), name.into()));
    assert_eq!(into.get(selector).sel, name);
}
