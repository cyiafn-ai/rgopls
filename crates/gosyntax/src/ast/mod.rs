//! The syntax tree: a port of `go/ast`'s node types onto arenas.
//!
//! A [`Tree`] holds every node of one file. Nodes are the structs of
//! `go/ast`, field for field, with two changes that make them small: a
//! child is a 32-bit id where Go has a pointer or an interface, and text is
//! a position in the source where Go has a string.

/// Evaluates `$body` with `$typed` bound to the id that a tagged id
/// names in the arena of its kind, once for each kind in the list.
macro_rules! with_kind {
    ($id:expr, |$typed:ident| $body:expr, $kind:ident { $($variant:ident)+ }) => {
        match $id.kind() {
            $($kind::$variant($typed) => $body,)+
        }
    };
}

/// Evaluates `$body` with `$typed` bound to the id of the expression `$id`
/// in the arena of its kind.
macro_rules! with_expr_id {
    ($id:expr, |$typed:ident| $body:expr) => {
        with_kind!($id, |$typed| $body, Expr {
            Bad Ident Ellipsis BasicLit FuncLit CompositeLit Paren Selector Index IndexList
            Slice TypeAssert Call Star Unary Binary KeyValue ArrayType StructType FuncType
            InterfaceType MapType ChanType
        })
    };
}

/// Evaluates `$body` with `$typed` bound to the id of the statement `$id`
/// in the arena of its kind.
macro_rules! with_stmt_id {
    ($id:expr, |$typed:ident| $body:expr) => {
        with_kind!($id, |$typed| $body, Stmt {
            Bad Decl Empty Labeled Expr Send IncDec Assign Go Defer Return Branch Block If Case
            Switch TypeSwitch Comm Select For Range
        })
    };
}

/// Evaluates `$body` with `$typed` bound to the id of the spec `$id` in
/// the arena of its kind.
macro_rules! with_spec_id {
    ($id:expr, |$typed:ident| $body:expr) => {
        with_kind!($id, |$typed| $body, Spec { Import Value Type })
    };
}

/// Evaluates `$body` with `$typed` bound to the id of the declaration
/// `$id` in the arena of its kind.
macro_rules! with_decl_id {
    ($id:expr, |$typed:ident| $body:expr) => {
        with_kind!($id, |$typed| $body, Decl { Bad Gen Func })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the expression
/// `$id`, whatever its kind.
macro_rules! with_expr {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_expr_id!($id, |typed| {
            let $node = $tree.get(typed);
            $body
        })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the statement
/// `$id`, whatever its kind.
macro_rules! with_stmt {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_stmt_id!($id, |typed| {
            let $node = $tree.get(typed);
            $body
        })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the spec `$id`.
macro_rules! with_spec {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_spec_id!($id, |typed| {
            let $node = $tree.get(typed);
            $body
        })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the declaration
/// `$id`.
macro_rules! with_decl {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_decl_id!($id, |typed| {
            let $node = $tree.get(typed);
            $body
        })
    };
}

mod comment;
mod decls;
mod directive;
mod exprs;
mod extent;
mod fields;
mod id;
mod pos;
mod remap;
mod slots;
mod stmts;
#[cfg(test)]
mod tests;
mod tree;

pub use comment::{group_text, is_directive, tool_len};
pub use decls::{
    BadDecl, Comment, CommentGroup, Field, FieldList, File, FuncDecl, GenDecl, ImportSpec,
    TypeSpec, ValueSpec,
};
pub use directive::{Directive, DirectiveArg};
pub use exprs::{
    ArrayType, BadExpr, BasicLit, BinaryExpr, CallExpr, ChanDir, ChanType, CompositeLit, Ellipsis,
    FuncLit, FuncType, Ident, IndexExpr, IndexListExpr, InterfaceType, KeyValueExpr, MapType,
    ParenExpr, SelectorExpr, SliceExpr, StarExpr, StructType, TypeAssertExpr, UnaryExpr,
};
pub use fields::{Fields, Visitor, children, go_name, visit};
pub(crate) use id::MAX_NODES;
pub use id::{Decl, DeclId, Expr, ExprId, Id, List, Spec, SpecId, Stmt, StmtId};
pub use pos::Pos;
pub use remap::{graft, replace};
pub use slots::Slots;
pub use stmts::{
    AssignStmt, BadStmt, BlockStmt, BranchStmt, CaseClause, CommClause, DeclStmt, DeferStmt,
    EmptyStmt, ExprStmt, ForStmt, GoStmt, IfStmt, IncDecStmt, LabeledStmt, RangeStmt, ReturnStmt,
    SelectStmt, SendStmt, SwitchStmt, TypeSwitchStmt,
};
pub use tree::{Arena, Stored, Tree};

/// Any node of a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// An expression or a type.
    Expr(ExprId),
    /// A statement.
    Stmt(StmtId),
    /// A spec of a declaration.
    Spec(SpecId),
    /// A declaration.
    Decl(DeclId),
    /// A field of a field list.
    Field(Id<Field>),
    /// A field list.
    FieldList(Id<FieldList>),
    /// A comment.
    Comment(Id<Comment>),
    /// A comment group.
    CommentGroup(Id<CommentGroup>),
    /// The file.
    File,
}

/// Converts between [`Node`] and the ids of the node types that are not
/// behind a tagged id.
macro_rules! plain_nodes {
    ($($variant:ident),+) => {
        $(impl From<Id<$variant>> for Node {
            fn from(id: Id<$variant>) -> Self {
                Self::$variant(id)
            }
        }

        impl TryFrom<Node> for Id<$variant> {
            type Error = Node;

            fn try_from(node: Node) -> Result<Self, Node> {
                if let Node::$variant(id) = node {
                    return Ok(id);
                }
                Err(node)
            }
        })+
    };
}

plain_nodes!(Field, FieldList, Comment, CommentGroup);

/// The generic expression of `x[T]` or `x[T1, T2]`, else `x` itself:
/// the `x` of x/tools' `typeparams.UnpackIndexExpr`.
#[must_use]
pub fn unindex(tree: &Tree, x: ExprId) -> ExprId {
    if let Expr::Index(index) = x.kind() {
        tree.get(index).x
    } else if let Expr::IndexList(list) = x.kind() {
        tree.get(list).x
    } else {
        x
    }
}

/// `x` without the parentheses around it: Go's `ast.Unparen`.
#[must_use]
pub fn unparen(tree: &Tree, mut x: ExprId) -> ExprId {
    while let Expr::Paren(paren) = x.kind() {
        x = tree.get(paren).x;
    }
    x
}
