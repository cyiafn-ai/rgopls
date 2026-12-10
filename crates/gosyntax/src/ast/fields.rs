//! The fields of every node, by their Go names and in Go's order.
//!
//! This is the one place that lists what a node holds. A [`Visitor`] that
//! looks only at the child nodes walks the tree as `ast.Walk` does, and one
//! that looks at everything can print the tree as `ast.Fprint` does.

use super::id::{Decl, Expr, List, Spec, Stmt};
use super::pos::Pos;
use super::remap::{Mapper, Remap};
use super::tree::Stored;
use super::{Node, Tree, decls as d, exprs as e, stmts as s};
use crate::token::Token;

/// What is told the fields of a node, one call for each field. `name` is
/// the name of the field in `go/ast`.
pub trait Visitor {
    /// A position.
    fn pos(&mut self, name: &'static str, pos: Pos);
    /// A token: an operator, a keyword or the kind of a literal.
    fn token(&mut self, name: &'static str, token: Token);
    /// A flag.
    fn flag(&mut self, name: &'static str, flag: bool);
    /// The direction of a channel type.
    fn dir(&mut self, name: &'static str, dir: e::ChanDir);
    /// A child node, or `None` where the node has no such child.
    fn node<N: Into<Node>>(&mut self, name: &'static str, node: Option<N>);
    /// A list of child nodes.
    fn nodes<I: Iterator<Item = Node>>(&mut self, name: &'static str, nodes: I);
}

/// A node type that can tell a [`Visitor`] its fields.
pub trait Fields {
    /// The name of the type in `go/ast`.
    const NAME: &'static str;

    /// Tells `visitor` every field of the node, in Go's order. The text of
    /// an identifier, a literal or a comment is not a field here: it is in
    /// the source.
    fn fields<V: Visitor>(&self, tree: &Tree, visitor: &mut V);
}

/// The children that a list of ids names.
fn ids<'tree, T>(tree: &'tree Tree, list: List<T>) -> impl Iterator<Item = Node> + 'tree
where
    T: Stored + Into<Node> + 'tree,
{
    tree.list(list).iter().map(|&id| id.into())
}

/// The children that are the values of `list` themselves.
fn values<T>(list: List<T>) -> impl Iterator<Item = Node>
where
    Node: From<super::Id<T>>,
{
    (0..list.len()).map(move |index| Node::from(list.id(index)))
}

/// Tells a [`Visitor`] one field of `$n`, by the kind of the field.
macro_rules! tell {
    ($v:ident, $t:ident, $n:ident, pos $name:ident $field:ident) => {
        $v.pos(stringify!($name), $n.$field)
    };
    ($v:ident, $t:ident, $n:ident, token $name:ident $field:ident) => {
        $v.token(stringify!($name), $n.$field)
    };
    ($v:ident, $t:ident, $n:ident, flag $name:ident $field:ident) => {
        $v.flag(stringify!($name), $n.$field)
    };
    ($v:ident, $t:ident, $n:ident, dir $name:ident $field:ident) => {
        $v.dir(stringify!($name), $n.$field)
    };
    ($v:ident, $t:ident, $n:ident, node $name:ident $field:ident) => {
        $v.node(stringify!($name), Some($n.$field))
    };
    ($v:ident, $t:ident, $n:ident, opt $name:ident $field:ident) => {
        $v.node(stringify!($name), $n.$field)
    };
    ($v:ident, $t:ident, $n:ident, list $name:ident $field:ident) => {
        $v.nodes(stringify!($name), ids($t, $n.$field))
    };
    ($v:ident, $t:ident, $n:ident, values $name:ident $field:ident) => {
        $v.nodes(stringify!($name), values($n.$field))
    };
}

/// Shows a [`Mapper`] one field of `$n` that it may change: a position or
/// a child. Tokens, flags and directions stay as they are.
macro_rules! show {
    ($m:ident, $n:ident, pos $field:ident) => {
        $m.pos(&mut $n.$field)
    };
    ($m:ident, $n:ident, node $field:ident) => {
        $m.child(&mut $n.$field)
    };
    ($m:ident, $n:ident, opt $field:ident) => {
        if let Some(child) = &mut $n.$field {
            $m.child(child);
        }
    };
    ($m:ident, $n:ident, list $field:ident) => {
        $m.list(&mut $n.$field)
    };
    ($m:ident, $n:ident, values $field:ident) => {
        $m.values(&mut $n.$field)
    };
    ($m:ident, $n:ident, $other:ident $field:ident) => {};
}

/// Implements [`Fields`] and [`Remap`] for node types from one table: each
/// entry is the type and its fields in Go's order, each field as its kind,
/// its Go name and its name here.
macro_rules! fields {
    ($($from:ident :: $node:ident { $($kind:ident $name:ident $field:ident;)* })+) => {
        $(impl Fields for $from::$node {
            const NAME: &'static str = stringify!($node);

            fn fields<V: Visitor>(&self, tree: &Tree, visitor: &mut V) {
                let (_, node): (&Tree, &Self) = (tree, self);
                $(tell!(visitor, tree, node, $kind $name $field);)*
            }
        }

        impl Remap for $from::$node {
            fn remap<M: Mapper>(&mut self, mapper: &mut M) {
                let node = self;
                $(show!(mapper, node, $kind $field);)*
            }
        })+
    };
}

fields! {
    e::BadExpr { pos From from; pos To to; }
    e::Ident { pos NamePos pos; }
    e::Ellipsis { pos Ellipsis ellipsis; opt Elt elt; }
    e::BasicLit { pos ValuePos pos; pos ValueEnd end; token Kind kind; }
    e::FuncLit { node Type ty; node Body body; }
    e::CompositeLit {
        opt Type ty;
        pos Lbrace lbrace;
        list Elts elts;
        pos Rbrace rbrace;
    }
    e::ParenExpr { pos Lparen lparen; node X x; pos Rparen rparen; }
    e::SelectorExpr { node X x; node Sel sel; }
    e::IndexExpr {
        node X x;
        pos Lbrack lbrack;
        node Index index;
        pos Rbrack rbrack;
    }
    e::IndexListExpr {
        node X x;
        pos Lbrack lbrack;
        list Indices indices;
        pos Rbrack rbrack;
    }
    e::SliceExpr {
        node X x;
        pos Lbrack lbrack;
        opt Low low;
        opt High high;
        opt Max max;
        flag Slice3 slice3;
        pos Rbrack rbrack;
    }
    e::TypeAssertExpr {
        node X x;
        pos Lparen lparen;
        opt Type ty;
        pos Rparen rparen;
    }
    e::CallExpr {
        node Fun fun;
        pos Lparen lparen;
        list Args args;
        pos Ellipsis ellipsis;
        pos Rparen rparen;
    }
    e::StarExpr { pos Star star; node X x; }
    e::UnaryExpr { pos OpPos op_pos; token Op op; node X x; }
    e::BinaryExpr {
        node X x;
        pos OpPos op_pos;
        token Op op;
        node Y y;
    }
    e::KeyValueExpr { node Key key; pos Colon colon; node Value value; }
    e::ArrayType { pos Lbrack lbrack; opt Len len; node Elt elt; }
    e::StructType { pos Struct struct_pos; node Fields fields; }
    e::FuncType {
        pos Func func_pos;
        opt TypeParams type_params;
        node Params params;
        opt Results results;
    }
    e::InterfaceType { pos Interface interface_pos; node Methods methods; }
    e::MapType { pos Map map_pos; node Key key; node Value value; }
    e::ChanType {
        pos Begin begin;
        pos Arrow arrow;
        dir Dir dir;
        node Value value;
    }
    s::BadStmt { pos From from; pos To to; }
    s::DeclStmt { node Decl decl; }
    s::EmptyStmt { pos Semicolon semicolon; flag Implicit implicit; }
    s::LabeledStmt { node Label label; pos Colon colon; node Stmt stmt; }
    s::ExprStmt { node X x; }
    s::SendStmt { node Chan chan; pos Arrow arrow; node Value value; }
    s::IncDecStmt { node X x; pos TokPos tok_pos; token Tok tok; }
    s::AssignStmt {
        list Lhs lhs;
        pos TokPos tok_pos;
        token Tok tok;
        list Rhs rhs;
    }
    s::GoStmt { pos Go go_pos; node Call call; }
    s::DeferStmt { pos Defer defer_pos; node Call call; }
    s::ReturnStmt { pos Return return_pos; list Results results; }
    s::BranchStmt { pos TokPos tok_pos; token Tok tok; opt Label label; }
    s::BlockStmt { pos Lbrace lbrace; list List list; pos Rbrace rbrace; }
    s::IfStmt {
        pos If if_pos;
        opt Init init;
        node Cond cond;
        node Body body;
        opt Else els;
    }
    s::CaseClause {
        pos Case case_pos;
        list List list;
        pos Colon colon;
        list Body body;
    }
    s::SwitchStmt {
        pos Switch switch_pos;
        opt Init init;
        opt Tag tag;
        node Body body;
    }
    s::TypeSwitchStmt {
        pos Switch switch_pos;
        opt Init init;
        node Assign assign;
        node Body body;
    }
    s::CommClause {
        pos Case case_pos;
        opt Comm comm;
        pos Colon colon;
        list Body body;
    }
    s::SelectStmt { pos Select select_pos; node Body body; }
    s::ForStmt {
        pos For for_pos;
        opt Init init;
        opt Cond cond;
        opt Post post;
        node Body body;
    }
    s::RangeStmt {
        pos For for_pos;
        opt Key key;
        opt Value value;
        pos TokPos tok_pos;
        token Tok tok;
        pos Range range_pos;
        node X x;
        node Body body;
    }
    d::ImportSpec {
        opt Doc doc;
        opt Name name;
        node Path path;
        opt Comment comment;
    }
    d::ValueSpec {
        opt Doc doc;
        list Names names;
        opt Type ty;
        list Values values;
        opt Comment comment;
    }
    d::TypeSpec {
        opt Doc doc;
        node Name name;
        opt TypeParams type_params;
        pos Assign assign;
        node Type ty;
        opt Comment comment;
    }
    d::BadDecl { pos From from; pos To to; }
    d::GenDecl {
        opt Doc doc;
        pos TokPos tok_pos;
        token Tok tok;
        pos Lparen lparen;
        list Specs specs;
        pos Rparen rparen;
    }
    d::FuncDecl {
        opt Doc doc;
        opt Recv recv;
        node Name name;
        node Type ty;
        opt Body body;
    }
    d::Field {
        opt Doc doc;
        list Names names;
        node Type ty;
        opt Tag tag;
        opt Comment comment;
    }
    d::FieldList { pos Opening opening; values List list; pos Closing closing; }
    d::Comment { pos Slash slash; }
    d::CommentGroup { values List list; }
    d::File {
        opt Doc doc;
        pos Package package_pos;
        opt Name name;
        list Decls decls;
        pos FileStart start;
        pos FileEnd end;
    }
}

/// The Go name of the type of `node`, after telling `visitor` its fields.
fn tell<F: Fields, V: Visitor>(node: &F, tree: &Tree, visitor: &mut V) -> &'static str {
    node.fields(tree, visitor);
    F::NAME
}

/// Tells `visitor` the fields of `node` and returns the name of its type
/// in `go/ast`.
///
/// The fields of the file leave out Go's `Imports` and `Comments`, which
/// are [`Tree::all`] of [`d::ImportSpec`] and of [`d::CommentGroup`]: `ast.Walk`
/// does not visit them either.
pub fn visit<V: Visitor>(tree: &Tree, node: Node, visitor: &mut V) -> &'static str {
    match node {
        Node::Expr(id) => with_expr!(tree, id, |n| tell(&n, tree, visitor)),
        Node::Stmt(id) => with_stmt!(tree, id, |n| tell(&n, tree, visitor)),
        Node::Spec(id) => with_spec!(tree, id, |n| tell(&n, tree, visitor)),
        Node::Decl(id) => with_decl!(tree, id, |n| tell(&n, tree, visitor)),
        Node::Field(id) => tell(&tree.get(id), tree, visitor),
        Node::FieldList(id) => tell(&tree.get(id), tree, visitor),
        Node::Comment(id) => tell(&tree.get(id), tree, visitor),
        Node::CommentGroup(id) => tell(&tree.get(id), tree, visitor),
        Node::File => tell(&tree.file(), tree, visitor),
    }
}

/// A [`Visitor`] that keeps the child nodes and nothing else.
struct Children<'out>(&'out mut Vec<Node>);

impl Visitor for Children<'_> {
    fn pos(&mut self, _name: &'static str, _pos: Pos) {}

    fn token(&mut self, _name: &'static str, _token: Token) {}

    fn flag(&mut self, _name: &'static str, _flag: bool) {}

    fn dir(&mut self, _name: &'static str, _dir: e::ChanDir) {}

    fn node<N: Into<Node>>(&mut self, _name: &'static str, node: Option<N>) {
        self.0.extend(node.map(Into::into));
    }

    fn nodes<I: Iterator<Item = Node>>(&mut self, _name: &'static str, nodes: I) {
        self.0.extend(nodes);
    }
}

/// Appends the nodes that `node` holds to `out`, in source order: what
/// `ast.Walk` goes on to from `node`.
pub fn children(tree: &Tree, node: Node, out: &mut Vec<Node>) {
    visit(tree, node, &mut Children(out));
}

/// The name of the type of `node` in `go/ast`, such as `CallExpr`.
#[must_use]
pub fn go_name(tree: &Tree, node: Node) -> &'static str {
    visit(tree, node, &mut Children(&mut Vec::new()))
}
