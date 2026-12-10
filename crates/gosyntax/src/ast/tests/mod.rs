//! Tests of the tree's own promises: how small ids and nodes are, what
//! an id names, and what a tree does at the edge of its room.
//!
//! What the nodes hold after a parse, and where each starts and ends, is
//! tested with the parser, against Go.

mod comment;
mod directive;
mod remap;
mod slots;

use super::{
    BadExpr, BasicLit, BinaryExpr, CallExpr, ChanDir, ChanType, Decl, DeclId, Expr, ExprId,
    FuncDecl, Id, Ident, List, MAX_NODES, Node, ParenExpr, Pos, RangeStmt, SelectorExpr, Spec,
    SpecId, Stmt, StmtId, Tree, TypeSpec, Visitor, unparen, visit,
};
use crate::token::Token;

#[test]
fn ids_and_the_commonest_nodes_are_a_few_bytes() {
    assert_eq!(size_of::<Pos>(), 4);
    assert_eq!(size_of::<Option<Id<Ident>>>(), 4);
    assert_eq!(size_of::<Option<ExprId>>(), 4);
    assert_eq!(size_of::<Option<StmtId>>(), 4);
    assert_eq!(size_of::<List<ExprId>>(), 8);
    // Identifiers, literals, selectors and calls are two thirds of the
    // nodes of Go's own source.
    assert_eq!(size_of::<Ident>(), 8);
    assert_eq!(size_of::<BasicLit>(), 12);
    assert_eq!(size_of::<SelectorExpr>(), 8);
    assert_eq!(size_of::<CallExpr>(), 24);
    assert_eq!(size_of::<BinaryExpr>(), 16);
}

#[test]
fn an_id_names_the_node_at_its_index() {
    for index in [0, 1, 77, MAX_NODES - 1] {
        assert_eq!(Id::<Ident>::at(index).index(), index);
    }
    assert_eq!(Id::<Ident>::default().index(), 0);
}

#[test]
fn a_tagged_id_keeps_the_kind_and_the_index() {
    for index in [0, 1, 77, MAX_NODES - 1] {
        let bad = Id::<BadExpr>::at(index);
        assert_eq!(ExprId::from(bad).kind(), Expr::Bad(bad));
        let chan = Id::<ChanType>::at(index);
        assert_eq!(ExprId::from(chan).kind(), Expr::ChanType(chan));
        let range = Id::<RangeStmt>::at(index);
        assert_eq!(StmtId::from(range).kind(), Stmt::Range(range));
        let ty = Id::<TypeSpec>::at(index);
        assert_eq!(SpecId::from(ty).kind(), Spec::Type(ty));
        let func = Id::<FuncDecl>::at(index);
        assert_eq!(DeclId::from(func).kind(), Decl::Func(func));
        assert_eq!(Node::from(func), Node::Decl(func.into()));
    }
    assert_eq!(ExprId::default().kind(), Expr::Bad(Id::default()));
}

#[test]
fn positions_are_offsets_plus_one_and_none_sorts_first() {
    assert!(!Pos::NONE.is_valid());
    assert!(Pos::at(0).is_valid());
    assert!(Pos::NONE < Pos::at(0));
    assert_eq!(Pos::default(), Pos::NONE);
    assert_eq!(Pos::at(7).offset(), 7);
    assert_eq!(Pos::NONE.offset(), 0);
    assert_eq!(Pos::at(7).plus(3), Pos::at(10));
    assert_eq!(Pos::at(7).minus(3), Pos::at(4));
    assert_eq!(Pos::at(u32::MAX).plus(1), Pos::at(u32::MAX));
}

/// A tree with the names `a`, `b` and `c`, as one list.
fn three_names() -> (Tree, List<Id<Ident>>) {
    let mut tree = Tree::default();
    let ident = |offset| Ident {
        pos: Pos::at(offset),
        len: 1,
    };
    let ids = [0, 2, 4].map(|offset| tree.push(ident(offset)));
    let list = tree.push_list(&ids);
    (tree, list)
}

#[test]
fn a_tree_gives_nodes_lists_and_ids_back() {
    let (tree, list) = three_names();
    let names: Vec<&[u8]> = (tree.list(list).iter())
        .map(|&id| tree.get(id).name(b"a b c"))
        .collect();
    assert_eq!(names, [b"a", b"b", b"c"]);
    assert_eq!(tree.ids::<Ident>().collect::<Vec<_>>(), tree.list(list));
    assert_eq!(tree.all::<Ident>().len(), 3);
    assert_eq!((list.len(), list.is_empty()), (3, false));
    assert!(List::<ExprId>::default().is_empty());
    // An id from another tree names a node of zeros here.
    assert_eq!(tree.get(Id::<Ident>::at(3)), Ident::default());
    assert_eq!(tree.get(Id::<CallExpr>::at(0)), CallExpr::default());
    assert!(tree.heap_bytes() >= 3 * size_of::<Ident>());
}

#[test]
fn a_full_tree_drops_new_nodes_and_says_so() {
    let (mut tree, _) = three_names();
    tree.limit(4);
    let fourth = tree.push(Ident::default());
    assert_eq!((fourth.index(), tree.is_full()), (3, false));
    // The fifth has no room: the answer is the last node there is.
    let fifth = tree.push(Ident {
        pos: Pos::at(9),
        len: 1,
    });
    assert_eq!((fifth.index(), tree.is_full()), (3, true));
    assert_eq!(tree.all::<Ident>().len(), 4);
    // Other kinds have their own room.
    assert_eq!(tree.push(BadExpr::default()).index(), 0);
}

#[test]
fn a_made_up_name_is_an_underscore_one_byte_wide() {
    let mut tree = Tree::default();
    let made_up = tree.push(Ident {
        pos: Pos::at(4),
        len: 0,
    });
    assert_eq!(tree.get(made_up).name(b"x = "), b"_");
    assert_eq!(tree.end(made_up), Pos::at(5));
    let set = Ident {
        pos: Pos::at(0),
        len: 1,
    };
    tree.set(made_up, set);
    assert_eq!(tree.get(made_up).name(b"x = "), b"x");
}

#[test]
fn unparen_removes_every_pair_of_parentheses() {
    let mut tree = Tree::default();
    let x: ExprId = tree.push(Ident::default()).into();
    let paren = |tree: &mut Tree, x| {
        ExprId::from(tree.push(ParenExpr {
            x,
            ..ParenExpr::default()
        }))
    };
    let once = paren(&mut tree, x);
    let twice = paren(&mut tree, once);
    assert_eq!(unparen(&tree, twice), x);
    assert_eq!(unparen(&tree, x), x);
    assert_eq!(tree.pos(twice), Pos::NONE);
}

/// Records the names of the fields of one node.
#[derive(Default)]
struct Names(Vec<&'static str>);

impl Visitor for Names {
    fn pos(&mut self, name: &'static str, _pos: Pos) {
        self.0.push(name);
    }

    fn token(&mut self, name: &'static str, _token: Token) {
        self.0.push(name);
    }

    fn flag(&mut self, name: &'static str, _flag: bool) {
        self.0.push(name);
    }

    fn dir(&mut self, name: &'static str, _dir: ChanDir) {
        self.0.push(name);
    }

    fn node<N: Into<Node>>(&mut self, name: &'static str, _node: Option<N>) {
        self.0.push(name);
    }

    fn nodes<I: Iterator<Item = Node>>(&mut self, name: &'static str, _nodes: I) {
        self.0.push(name);
    }
}

#[test]
fn a_node_tells_its_fields_by_their_go_names_in_go_order() {
    let mut tree = Tree::default();
    let call = tree.push(CallExpr::default());
    let mut names = Names::default();
    assert_eq!(visit(&tree, Node::from(call), &mut names), "CallExpr");
    assert_eq!(names.0, ["Fun", "Lparen", "Args", "Ellipsis", "Rparen"]);
    let mut names = Names::default();
    assert_eq!(visit(&tree, Node::File, &mut names), "File");
    assert_eq!(
        names.0,
        ["Doc", "Package", "Name", "Decls", "FileStart", "FileEnd"]
    );
}
