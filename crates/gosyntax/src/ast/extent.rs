//! Where a node starts and ends: Go's `Pos` and `End` methods.
//!
//! Go's methods call each other down the tree: the end of `a + b` is the
//! end of `b`. A parsed tree can be a hundred thousand nodes deep, so here
//! each node only says where its edge is or which child shares it, and one
//! loop follows the children.

use super::id::{Decl, Expr, Spec, Stmt};
use super::pos::Pos;
use super::{Node, Tree, decls as d, exprs as e, stmts as s};

/// One edge of a node: a position, or the same edge of a child.
enum Edge {
    At(Pos),
    Of(Node),
}

use Edge::At;

/// The edge of the child `node`.
fn of<N: Into<Node>>(node: N) -> Edge {
    Edge::Of(node.into())
}

/// The edge of the child `node`, or `otherwise` without the child.
fn of_or<N: Into<Node>>(node: Option<N>, otherwise: Pos) -> Edge {
    node.map_or(At(otherwise), of)
}

/// The position after the closing bracket at `bracket`.
const fn after(bracket: Pos) -> Edge {
    At(bracket.plus(1))
}

/// Where a node's first and last bytes are.
trait Extent {
    fn first_edge(&self, tree: &Tree) -> Edge;
    fn last_edge(&self, tree: &Tree) -> Edge;
}

/// Implements [`Extent`] for node types. Each line is the type, its start
/// and its end, as expressions over the node `$n` and the tree `$t`.
macro_rules! extents {
    ($n:ident, $t:ident; $($node:ty => $start:expr, $end:expr;)+) => {
        $(impl Extent for $node {
            fn first_edge(&self, $t: &Tree) -> Edge {
                let (_, $n): (&Tree, &Self) = ($t, self);
                $start
            }

            fn last_edge(&self, $t: &Tree) -> Edge {
                let (_, $n): (&Tree, &Self) = ($t, self);
                $end
            }
        })+
    };
}

extents! { n, tree;
    e::BadExpr => At(n.from), At(n.to);
    e::Ident => At(n.pos), At(n.end());
    e::Ellipsis => At(n.ellipsis), of_or(n.elt, n.ellipsis.plus(3));
    e::BasicLit => At(n.pos), At(n.end);
    e::FuncLit => of(n.ty), of(n.body);
    e::CompositeLit => of_or(n.ty, n.lbrace), after(n.rbrace);
    e::ParenExpr => At(n.lparen), after(n.rparen);
    e::SelectorExpr => of(n.x), of(n.sel);
    e::IndexExpr => of(n.x), after(n.rbrack);
    e::IndexListExpr => of(n.x), after(n.rbrack);
    e::SliceExpr => of(n.x), after(n.rbrack);
    e::TypeAssertExpr => of(n.x), after(n.rparen);
    e::CallExpr => of(n.fun), after(n.rparen);
    e::StarExpr => At(n.star), of(n.x);
    e::UnaryExpr => At(n.op_pos), of(n.x);
    e::BinaryExpr => of(n.x), of(n.y);
    e::KeyValueExpr => of(n.key), of(n.value);
    e::ArrayType => At(n.lbrack), of(n.elt);
    e::StructType => At(n.struct_pos), of(n.fields);
    e::FuncType =>
        if n.func_pos.is_valid() { At(n.func_pos) } else { of(n.params) },
        of(n.results.unwrap_or(n.params));
    e::InterfaceType => At(n.interface_pos), of(n.methods);
    e::MapType => At(n.map_pos), of(n.value);
    e::ChanType => At(n.begin), of(n.value);
    s::BadStmt => At(n.from), At(n.to);
    s::DeclStmt => of(n.decl), of(n.decl);
    s::EmptyStmt => At(n.semicolon), At(n.semicolon.plus(u32::from(!n.implicit)));
    s::LabeledStmt => of(n.label), of(n.stmt);
    s::ExprStmt => of(n.x), of(n.x);
    s::SendStmt => of(n.chan), of(n.value);
    s::IncDecStmt => of(n.x), At(n.tok_pos.plus(2));
    s::AssignStmt =>
        of_or(tree.list(n.lhs).first().copied(), n.tok_pos),
        of_or(tree.list(n.rhs).last().copied(), n.tok_pos);
    s::GoStmt => At(n.go_pos), of(n.call);
    s::DeferStmt => At(n.defer_pos), of(n.call);
    s::ReturnStmt =>
        At(n.return_pos),
        of_or(tree.list(n.results).last().copied(), n.return_pos.plus(6));
    s::BranchStmt => At(n.tok_pos), of_or(n.label, n.tok_pos.plus(width(n.tok.as_str())));
    s::BlockStmt => At(n.lbrace), block_end(tree, n);
    s::IfStmt => At(n.if_pos), n.els.map_or_else(|| of(n.body), of);
    s::CaseClause => At(n.case_pos), of_or(tree.list(n.body).last().copied(), n.colon.plus(1));
    s::SwitchStmt => At(n.switch_pos), of(n.body);
    s::TypeSwitchStmt => At(n.switch_pos), of(n.body);
    s::CommClause => At(n.case_pos), of_or(tree.list(n.body).last().copied(), n.colon.plus(1));
    s::SelectStmt => At(n.select_pos), of(n.body);
    s::ForStmt => At(n.for_pos), of(n.body);
    s::RangeStmt => At(n.for_pos), of(n.body);
    d::ImportSpec => n.name.map_or_else(|| of(n.path), of), of(n.path);
    d::ValueSpec => of_or(tree.list(n.names).first().copied(), Pos::NONE), value_spec_end(tree, n);
    d::TypeSpec => of(n.name), of(n.ty);
    d::BadDecl => At(n.from), At(n.to);
    d::GenDecl =>
        At(n.tok_pos),
        if n.rparen.is_valid() {
            after(n.rparen)
        } else {
            of_or(tree.list(n.specs).first().copied(), Pos::NONE)
        };
    d::FuncDecl => of(n.ty), n.body.map_or_else(|| of(n.ty), of);
    d::Field =>
        tree.list(n.names).first().map_or_else(|| of(n.ty), |&name| of(name)),
        n.tag.map_or_else(|| of(n.ty), of);
    d::FieldList =>
        if n.opening.is_valid() { At(n.opening) } else { field_edge(n, 0) },
        if n.closing.is_valid() { after(n.closing) } else { field_edge(n, n.list.len()) };
    d::Comment => At(n.slash), At(n.end.minus(n.carriage_returns));
    d::CommentGroup => comment_edge(*n, 1), comment_edge(*n, n.list.len());
    d::File => At(n.package_pos), file_end(tree, n);
}

/// The length of a keyword as a distance between positions.
fn width(keyword: &str) -> u32 {
    u32::try_from(keyword.len()).unwrap_or(0)
}

/// The end of a block, whose closing brace the source may lack.
fn block_end(tree: &Tree, block: &s::BlockStmt) -> Edge {
    if block.rbrace.is_valid() {
        after(block.rbrace)
    } else {
        of_or(tree.list(block.list).last().copied(), block.lbrace.plus(1))
    }
}

/// The end of a value spec: its last value, else its type, else its last
/// name.
fn value_spec_end(tree: &Tree, spec: &d::ValueSpec) -> Edge {
    if let Some(&value) = tree.list(spec.values).last() {
        of(value)
    } else if let Some(ty) = spec.ty {
        of(ty)
    } else {
        of_or(tree.list(spec.names).last().copied(), Pos::NONE)
    }
}

/// The edge of the field before the index `ordinal` of a list without
/// brackets, which is the first field for 0. A list without fields has no
/// position.
fn field_edge(list: &d::FieldList, ordinal: usize) -> Edge {
    if list.list.is_empty() {
        At(Pos::NONE)
    } else {
        of(list.list.id(ordinal.saturating_sub(1)))
    }
}

/// The edge of the comment number `ordinal` of a group, counted from 1.
fn comment_edge(group: d::CommentGroup, ordinal: usize) -> Edge {
    if group.list.is_empty() {
        At(Pos::NONE)
    } else {
        of(group.list.id(ordinal - 1))
    }
}

/// The end of the last declaration of a file, or of its package name.
fn file_end(tree: &Tree, file: &d::File) -> Edge {
    if let Some(&decl) = tree.list(file.decls).last() {
        of(decl)
    } else {
        of_or(file.name, Pos::NONE)
    }
}

/// The start or the end of `node`, as `edge` picks.
fn edge_of<E: Extent>(node: &E, tree: &Tree, last: bool) -> Edge {
    if last {
        node.last_edge(tree)
    } else {
        node.first_edge(tree)
    }
}

/// One step down the tree: the wanted edge of `node`.
///
/// Never inlined: inside the loop of [`follow`] the compiler loads the
/// start and the length of every arena of the tree before the first
/// step, some hundred loads for a walk of two or three steps.
#[inline(never)]
fn step(tree: &Tree, node: Node, last: bool) -> Edge {
    match node {
        Node::Expr(id) => with_expr!(tree, id, |n| edge_of(&n, tree, last)),
        Node::Stmt(id) => with_stmt!(tree, id, |n| edge_of(&n, tree, last)),
        Node::Spec(id) => with_spec!(tree, id, |n| edge_of(&n, tree, last)),
        Node::Decl(id) => with_decl!(tree, id, |n| edge_of(&n, tree, last)),
        Node::Field(id) => edge_of(&tree.get(id), tree, last),
        Node::FieldList(id) => edge_of(&tree.get(id), tree, last),
        Node::Comment(id) => edge_of(&tree.get(id), tree, last),
        Node::CommentGroup(id) => edge_of(&tree.get(id), tree, last),
        Node::File => edge_of(&tree.file(), tree, last),
    }
}

/// Follows one edge of `node` down to a position.
fn follow(tree: &Tree, mut node: Node, last: bool) -> Pos {
    loop {
        match step(tree, node, last) {
            At(pos) => return pos,
            Edge::Of(child) => node = child,
        }
    }
}

/// Where `node` starts.
pub fn start(tree: &Tree, node: Node) -> Pos {
    follow(tree, node, false)
}

/// Just after `node`.
pub fn end(tree: &Tree, node: Node) -> Pos {
    follow(tree, node, true)
}
