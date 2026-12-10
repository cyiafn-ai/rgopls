//! The fields of every node, by their Go names and in Go's order.
//!
//! This is the one place that lists what a node holds. A [`Visitor`] that
//! looks only at the child nodes walks the tree as `ast.Walk` does, and one
//! that looks at everything can print the tree as `ast.Fprint` does.

use super::id::{Decl, Expr, List, Spec, Stmt};
use super::pos::Pos;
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

/// Implements [`Fields`] for node types. Each entry is the type and the
/// calls it makes on the visitor `$v`, over the node `$n` and the tree
/// `$t`.
macro_rules! fields {
    ($n:ident, $t:ident, $v:ident; $($from:ident :: $node:ident { $($call:expr;)* })+) => {
        $(impl Fields for $from::$node {
            const NAME: &'static str = stringify!($node);

            fn fields<V: Visitor>(&self, $t: &Tree, $v: &mut V) {
                let (_, $n): (&Tree, &Self) = ($t, self);
                $($call;)*
            }
        })+
    };
}

fields! { n, tree, v;
    e::BadExpr { v.pos("From", n.from); v.pos("To", n.to); }
    e::Ident { v.pos("NamePos", n.pos); }
    e::Ellipsis { v.pos("Ellipsis", n.ellipsis); v.node("Elt", n.elt); }
    e::BasicLit { v.pos("ValuePos", n.pos); v.pos("ValueEnd", n.end); v.token("Kind", n.kind); }
    e::FuncLit { v.node("Type", Some(n.ty)); v.node("Body", Some(n.body)); }
    e::CompositeLit {
        v.node("Type", n.ty);
        v.pos("Lbrace", n.lbrace);
        v.nodes("Elts", ids(tree, n.elts));
        v.pos("Rbrace", n.rbrace);
    }
    e::ParenExpr { v.pos("Lparen", n.lparen); v.node("X", Some(n.x)); v.pos("Rparen", n.rparen); }
    e::SelectorExpr { v.node("X", Some(n.x)); v.node("Sel", Some(n.sel)); }
    e::IndexExpr {
        v.node("X", Some(n.x));
        v.pos("Lbrack", n.lbrack);
        v.node("Index", Some(n.index));
        v.pos("Rbrack", n.rbrack);
    }
    e::IndexListExpr {
        v.node("X", Some(n.x));
        v.pos("Lbrack", n.lbrack);
        v.nodes("Indices", ids(tree, n.indices));
        v.pos("Rbrack", n.rbrack);
    }
    e::SliceExpr {
        v.node("X", Some(n.x));
        v.pos("Lbrack", n.lbrack);
        v.node("Low", n.low);
        v.node("High", n.high);
        v.node("Max", n.max);
        v.flag("Slice3", n.slice3);
        v.pos("Rbrack", n.rbrack);
    }
    e::TypeAssertExpr {
        v.node("X", Some(n.x));
        v.pos("Lparen", n.lparen);
        v.node("Type", n.ty);
        v.pos("Rparen", n.rparen);
    }
    e::CallExpr {
        v.node("Fun", Some(n.fun));
        v.pos("Lparen", n.lparen);
        v.nodes("Args", ids(tree, n.args));
        v.pos("Ellipsis", n.ellipsis);
        v.pos("Rparen", n.rparen);
    }
    e::StarExpr { v.pos("Star", n.star); v.node("X", Some(n.x)); }
    e::UnaryExpr { v.pos("OpPos", n.op_pos); v.token("Op", n.op); v.node("X", Some(n.x)); }
    e::BinaryExpr {
        v.node("X", Some(n.x));
        v.pos("OpPos", n.op_pos);
        v.token("Op", n.op);
        v.node("Y", Some(n.y));
    }
    e::KeyValueExpr { v.node("Key", Some(n.key)); v.pos("Colon", n.colon); v.node("Value", Some(n.value)); }
    e::ArrayType { v.pos("Lbrack", n.lbrack); v.node("Len", n.len); v.node("Elt", Some(n.elt)); }
    e::StructType { v.pos("Struct", n.struct_pos); v.node("Fields", Some(n.fields)); }
    e::FuncType {
        v.pos("Func", n.func_pos);
        v.node("TypeParams", n.type_params);
        v.node("Params", Some(n.params));
        v.node("Results", n.results);
    }
    e::InterfaceType { v.pos("Interface", n.interface_pos); v.node("Methods", Some(n.methods)); }
    e::MapType { v.pos("Map", n.map_pos); v.node("Key", Some(n.key)); v.node("Value", Some(n.value)); }
    e::ChanType {
        v.pos("Begin", n.begin);
        v.pos("Arrow", n.arrow);
        v.dir("Dir", n.dir);
        v.node("Value", Some(n.value));
    }
    s::BadStmt { v.pos("From", n.from); v.pos("To", n.to); }
    s::DeclStmt { v.node("Decl", Some(n.decl)); }
    s::EmptyStmt { v.pos("Semicolon", n.semicolon); v.flag("Implicit", n.implicit); }
    s::LabeledStmt { v.node("Label", Some(n.label)); v.pos("Colon", n.colon); v.node("Stmt", Some(n.stmt)); }
    s::ExprStmt { v.node("X", Some(n.x)); }
    s::SendStmt { v.node("Chan", Some(n.chan)); v.pos("Arrow", n.arrow); v.node("Value", Some(n.value)); }
    s::IncDecStmt { v.node("X", Some(n.x)); v.pos("TokPos", n.tok_pos); v.token("Tok", n.tok); }
    s::AssignStmt {
        v.nodes("Lhs", ids(tree, n.lhs));
        v.pos("TokPos", n.tok_pos);
        v.token("Tok", n.tok);
        v.nodes("Rhs", ids(tree, n.rhs));
    }
    s::GoStmt { v.pos("Go", n.go_pos); v.node("Call", Some(n.call)); }
    s::DeferStmt { v.pos("Defer", n.defer_pos); v.node("Call", Some(n.call)); }
    s::ReturnStmt { v.pos("Return", n.return_pos); v.nodes("Results", ids(tree, n.results)); }
    s::BranchStmt { v.pos("TokPos", n.tok_pos); v.token("Tok", n.tok); v.node("Label", n.label); }
    s::BlockStmt { v.pos("Lbrace", n.lbrace); v.nodes("List", ids(tree, n.list)); v.pos("Rbrace", n.rbrace); }
    s::IfStmt {
        v.pos("If", n.if_pos);
        v.node("Init", n.init);
        v.node("Cond", Some(n.cond));
        v.node("Body", Some(n.body));
        v.node("Else", n.els);
    }
    s::CaseClause {
        v.pos("Case", n.case_pos);
        v.nodes("List", ids(tree, n.list));
        v.pos("Colon", n.colon);
        v.nodes("Body", ids(tree, n.body));
    }
    s::SwitchStmt {
        v.pos("Switch", n.switch_pos);
        v.node("Init", n.init);
        v.node("Tag", n.tag);
        v.node("Body", Some(n.body));
    }
    s::TypeSwitchStmt {
        v.pos("Switch", n.switch_pos);
        v.node("Init", n.init);
        v.node("Assign", Some(n.assign));
        v.node("Body", Some(n.body));
    }
    s::CommClause {
        v.pos("Case", n.case_pos);
        v.node("Comm", n.comm);
        v.pos("Colon", n.colon);
        v.nodes("Body", ids(tree, n.body));
    }
    s::SelectStmt { v.pos("Select", n.select_pos); v.node("Body", Some(n.body)); }
    s::ForStmt {
        v.pos("For", n.for_pos);
        v.node("Init", n.init);
        v.node("Cond", n.cond);
        v.node("Post", n.post);
        v.node("Body", Some(n.body));
    }
    s::RangeStmt {
        v.pos("For", n.for_pos);
        v.node("Key", n.key);
        v.node("Value", n.value);
        v.pos("TokPos", n.tok_pos);
        v.token("Tok", n.tok);
        v.pos("Range", n.range_pos);
        v.node("X", Some(n.x));
        v.node("Body", Some(n.body));
    }
    d::ImportSpec {
        v.node("Doc", n.doc);
        v.node("Name", n.name);
        v.node("Path", Some(n.path));
        v.node("Comment", n.comment);
    }
    d::ValueSpec {
        v.node("Doc", n.doc);
        v.nodes("Names", ids(tree, n.names));
        v.node("Type", n.ty);
        v.nodes("Values", ids(tree, n.values));
        v.node("Comment", n.comment);
    }
    d::TypeSpec {
        v.node("Doc", n.doc);
        v.node("Name", Some(n.name));
        v.node("TypeParams", n.type_params);
        v.pos("Assign", n.assign);
        v.node("Type", Some(n.ty));
        v.node("Comment", n.comment);
    }
    d::BadDecl { v.pos("From", n.from); v.pos("To", n.to); }
    d::GenDecl {
        v.node("Doc", n.doc);
        v.pos("TokPos", n.tok_pos);
        v.token("Tok", n.tok);
        v.pos("Lparen", n.lparen);
        v.nodes("Specs", ids(tree, n.specs));
        v.pos("Rparen", n.rparen);
    }
    d::FuncDecl {
        v.node("Doc", n.doc);
        v.node("Recv", n.recv);
        v.node("Name", Some(n.name));
        v.node("Type", Some(n.ty));
        v.node("Body", n.body);
    }
    d::Field {
        v.node("Doc", n.doc);
        v.nodes("Names", ids(tree, n.names));
        v.node("Type", Some(n.ty));
        v.node("Tag", n.tag);
        v.node("Comment", n.comment);
    }
    d::FieldList { v.pos("Opening", n.opening); v.nodes("List", values(n.list)); v.pos("Closing", n.closing); }
    d::Comment { v.pos("Slash", n.slash); }
    d::CommentGroup { v.nodes("List", values(n.list)); }
    d::File {
        v.node("Doc", n.doc);
        v.pos("Package", n.package_pos);
        v.node("Name", n.name);
        v.nodes("Decls", ids(tree, n.decls));
        v.pos("FileStart", n.start);
        v.pos("FileEnd", n.end);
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
