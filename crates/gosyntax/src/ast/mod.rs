//! The syntax tree: a port of `go/ast`'s node types onto arenas.
//!
//! A [`Tree`] holds every node of one file. Nodes are the structs of
//! `go/ast`, field for field, with two changes that make them small: a
//! child is a 32-bit id where Go has a pointer or an interface, and text is
//! a position in the source where Go has a string.

/// Evaluates `$body` with `$node` bound to the node that a tagged id
/// names, once for each kind in the list.
macro_rules! with_node {
    ($tree:expr, $id:expr, |$node:ident| $body:expr, $kind:ident { $($variant:ident)+ }) => {
        match $id.kind() {
            $($kind::$variant(id) => {
                let $node = $tree.get(id);
                $body
            })+
        }
    };
}

/// Evaluates `$body` with `$node` bound to the node of the expression
/// `$id`, whatever its kind.
macro_rules! with_expr {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_node!($tree, $id, |$node| $body, Expr {
            Bad Ident Ellipsis BasicLit FuncLit CompositeLit Paren Selector Index IndexList
            Slice TypeAssert Call Star Unary Binary KeyValue ArrayType StructType FuncType
            InterfaceType MapType ChanType
        })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the statement
/// `$id`, whatever its kind.
macro_rules! with_stmt {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_node!($tree, $id, |$node| $body, Stmt {
            Bad Decl Empty Labeled Expr Send IncDec Assign Go Defer Return Branch Block If Case
            Switch TypeSwitch Comm Select For Range
        })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the spec `$id`.
macro_rules! with_spec {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_node!($tree, $id, |$node| $body, Spec { Import Value Type })
    };
}

/// Evaluates `$body` with `$node` bound to the node of the declaration
/// `$id`.
macro_rules! with_decl {
    ($tree:expr, $id:expr, |$node:ident| $body:expr) => {
        with_node!($tree, $id, |$node| $body, Decl { Bad Gen Func })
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
mod slots;
mod stmts;
#[cfg(test)]
mod tests;
mod tree;

pub use comment::{group_text, is_directive};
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
pub use slots::Slots;
pub use stmts::{
    AssignStmt, BadStmt, BlockStmt, BranchStmt, CaseClause, CommClause, DeclStmt, DeferStmt,
    EmptyStmt, ExprStmt, ForStmt, GoStmt, IfStmt, IncDecStmt, LabeledStmt, RangeStmt, ReturnStmt,
    SelectStmt, SendStmt, SwitchStmt, TypeSwitchStmt,
};
pub(crate) use tree::Arena;
pub use tree::{Stored, Tree};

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

impl From<Id<Field>> for Node {
    fn from(id: Id<Field>) -> Self {
        Self::Field(id)
    }
}

impl From<Id<FieldList>> for Node {
    fn from(id: Id<FieldList>) -> Self {
        Self::FieldList(id)
    }
}

impl From<Id<Comment>> for Node {
    fn from(id: Id<Comment>) -> Self {
        Self::Comment(id)
    }
}

impl From<Id<CommentGroup>> for Node {
    fn from(id: Id<CommentGroup>) -> Self {
        Self::CommentGroup(id)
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
