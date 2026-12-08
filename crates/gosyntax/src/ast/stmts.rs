//! The statement nodes: Go's `ast.Stmt` types, field for field.

use super::exprs::{CallExpr, Ident};
use super::id::{DeclId, ExprId, Id, List, StmtId};
use super::pos::Pos;
use crate::token::Token;

/// Source that the parser could not read as a statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BadStmt {
    /// Where the bad source starts.
    pub from: Pos,
    /// Just after the bad source.
    pub to: Pos,
}

/// A declaration in a statement list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DeclStmt {
    /// The declaration: a `const`, `type` or `var` declaration, or a bad
    /// one.
    pub decl: DeclId,
}

/// An empty statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EmptyStmt {
    /// Where the `;` is, or would be.
    pub semicolon: Pos,
    /// Whether the source has no `;` there.
    pub implicit: bool,
}

/// A statement with a label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LabeledStmt {
    /// The label.
    pub label: Id<Ident>,
    /// Where the `:` is.
    pub colon: Pos,
    /// The statement.
    pub stmt: StmtId,
}

/// An expression used as a statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ExprStmt {
    /// The expression.
    pub x: ExprId,
}

/// A send statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SendStmt {
    /// The channel.
    pub chan: ExprId,
    /// Where the `<-` is.
    pub arrow: Pos,
    /// The value sent.
    pub value: ExprId,
}

/// `x++` or `x--`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IncDecStmt {
    /// The operand.
    pub x: ExprId,
    /// Where the operator is.
    pub tok_pos: Pos,
    /// [`Token::Inc`] or [`Token::Dec`].
    pub tok: Token,
}

/// An assignment or a short variable declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AssignStmt {
    /// The left side.
    pub lhs: List<ExprId>,
    /// Where the operator is.
    pub tok_pos: Pos,
    /// The assignment operator, or [`Token::Define`].
    pub tok: Token,
    /// The right side.
    pub rhs: List<ExprId>,
}

/// A `go` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GoStmt {
    /// Where the `go` keyword is.
    pub go_pos: Pos,
    /// The call.
    pub call: Id<CallExpr>,
}

/// A `defer` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DeferStmt {
    /// Where the `defer` keyword is.
    pub defer_pos: Pos,
    /// The call.
    pub call: Id<CallExpr>,
}

/// A `return` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ReturnStmt {
    /// Where the `return` keyword is.
    pub return_pos: Pos,
    /// The results.
    pub results: List<ExprId>,
}

/// A `break`, `continue`, `goto` or `fallthrough` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BranchStmt {
    /// Where the keyword is.
    pub tok_pos: Pos,
    /// The keyword.
    pub tok: Token,
    /// The label.
    pub label: Option<Id<Ident>>,
}

/// A statement list in braces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockStmt {
    /// Where the `{` is.
    pub lbrace: Pos,
    /// The statements.
    pub list: List<StmtId>,
    /// Where the `}` is, if the source has it.
    pub rbrace: Pos,
}

/// An `if` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IfStmt {
    /// Where the `if` keyword is.
    pub if_pos: Pos,
    /// The statement before the condition.
    pub init: Option<StmtId>,
    /// The condition.
    pub cond: ExprId,
    /// The block run when the condition holds.
    pub body: Id<BlockStmt>,
    /// The `else` branch: a block or another `if` statement.
    pub els: Option<StmtId>,
}

/// A `case` or `default` clause of an expression or type switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CaseClause {
    /// Where the `case` or `default` keyword is.
    pub case_pos: Pos,
    /// The expressions or types. `default` has none.
    pub list: List<ExprId>,
    /// Where the `:` is.
    pub colon: Pos,
    /// The statements.
    pub body: List<StmtId>,
}

/// An expression switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SwitchStmt {
    /// Where the `switch` keyword is.
    pub switch_pos: Pos,
    /// The statement before the tag.
    pub init: Option<StmtId>,
    /// The tag expression.
    pub tag: Option<ExprId>,
    /// The clauses, each a [`CaseClause`].
    pub body: Id<BlockStmt>,
}

/// A type switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TypeSwitchStmt {
    /// Where the `switch` keyword is.
    pub switch_pos: Pos,
    /// The statement before the guard.
    pub init: Option<StmtId>,
    /// The guard: `x := y.(type)` or `y.(type)`.
    pub assign: StmtId,
    /// The clauses, each a [`CaseClause`].
    pub body: Id<BlockStmt>,
}

/// A `case` or `default` clause of a `select` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CommClause {
    /// Where the `case` or `default` keyword is.
    pub case_pos: Pos,
    /// The send or receive statement. `default` has none.
    pub comm: Option<StmtId>,
    /// Where the `:` is.
    pub colon: Pos,
    /// The statements.
    pub body: List<StmtId>,
}

/// A `select` statement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SelectStmt {
    /// Where the `select` keyword is.
    pub select_pos: Pos,
    /// The clauses, each a [`CommClause`].
    pub body: Id<BlockStmt>,
}

/// A `for` statement without a `range` clause.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ForStmt {
    /// Where the `for` keyword is.
    pub for_pos: Pos,
    /// The statement before the condition.
    pub init: Option<StmtId>,
    /// The condition.
    pub cond: Option<ExprId>,
    /// The statement run after each iteration.
    pub post: Option<StmtId>,
    /// The body.
    pub body: Id<BlockStmt>,
}

/// A `for` statement with a `range` clause.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RangeStmt {
    /// Where the `for` keyword is.
    pub for_pos: Pos,
    /// The first iteration variable.
    pub key: Option<ExprId>,
    /// The second iteration variable.
    pub value: Option<ExprId>,
    /// Where the `=` or `:=` is, if there are iteration variables.
    pub tok_pos: Pos,
    /// [`Token::Assign`] or [`Token::Define`], or [`Token::Illegal`]
    /// without iteration variables.
    pub tok: Token,
    /// Where the `range` keyword is.
    pub range_pos: Pos,
    /// The value ranged over.
    pub x: ExprId,
    /// The body.
    pub body: Id<BlockStmt>,
}
