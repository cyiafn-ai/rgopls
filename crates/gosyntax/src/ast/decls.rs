//! Fields, specs, declarations, comments and the file: the rest of Go's
//! `ast` node types, field for field.

use std::borrow::Cow;

use super::exprs::{BasicLit, FuncType, Ident, text};
use super::id::{DeclId, ExprId, Id, List, SpecId};
use super::pos::Pos;
use super::stmts::BlockStmt;
use crate::scanner::strip_carriage_returns;
use crate::token::Token;

/// One `//` or `/* */` comment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Comment {
    /// Where the first `/` is.
    pub slash: Pos,
    /// Just after the comment in the source. A `//` comment ends before
    /// its newline.
    pub end: Pos,
    /// How many carriage returns Go's `Comment.Text` lacks. Go's
    /// `Comment.End` is that many bytes before `end`.
    pub carriage_returns: u32,
}

impl Comment {
    /// The comment as Go's `Comment.Text` has it: the source text without
    /// its carriage returns. A comment that the parser found none to
    /// strip from is not read again.
    #[must_use]
    pub fn text(self, src: &[u8]) -> Cow<'_, [u8]> {
        let written = text(src, self.slash, self.end);
        if self.carriage_returns == 0 {
            return Cow::Borrowed(written);
        }
        strip_carriage_returns(written)
    }
}

/// Comments with no other token and no empty line between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CommentGroup {
    /// The comments. There is at least one.
    pub list: List<Comment>,
}

/// One field declaration of a struct, one method or embedded element of an
/// interface, or the parameters or results that share one type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Field {
    /// The comment above the field.
    pub doc: Option<Id<CommentGroup>>,
    /// The names. An embedded field and an unnamed parameter have none.
    pub names: List<Id<Ident>>,
    /// The type.
    pub ty: ExprId,
    /// The tag of a struct field.
    pub tag: Option<Id<BasicLit>>,
    /// The comment at the end of the line.
    pub comment: Option<Id<CommentGroup>>,
}

/// The fields of a struct, the elements of an interface, or a parameter,
/// result or type parameter list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FieldList {
    /// Where the opening bracket is. A result without parentheses has
    /// none.
    pub opening: Pos,
    /// The fields.
    pub list: List<Field>,
    /// Where the closing bracket is, if there is an opening one.
    pub closing: Pos,
}

/// One imported package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ImportSpec {
    /// The comment above the spec.
    pub doc: Option<Id<CommentGroup>>,
    /// The local name, which may be `.` or `_`.
    pub name: Option<Id<Ident>>,
    /// The import path. It is empty where the source has no string there.
    pub path: Id<BasicLit>,
    /// The comment at the end of the line.
    pub comment: Option<Id<CommentGroup>>,
}

/// Constants or variables declared together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ValueSpec {
    /// The comment above the spec.
    pub doc: Option<Id<CommentGroup>>,
    /// The names. There is at least one.
    pub names: List<Id<Ident>>,
    /// The type.
    pub ty: Option<ExprId>,
    /// The initial values.
    pub values: List<ExprId>,
    /// The comment at the end of the line.
    pub comment: Option<Id<CommentGroup>>,
}

/// One declared type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TypeSpec {
    /// The comment above the spec.
    pub doc: Option<Id<CommentGroup>>,
    /// The name.
    pub name: Id<Ident>,
    /// The type parameters.
    pub type_params: Option<Id<FieldList>>,
    /// Where the `=` of an alias declaration is.
    pub assign: Pos,
    /// The type.
    pub ty: ExprId,
    /// The comment at the end of the line.
    pub comment: Option<Id<CommentGroup>>,
}

/// Source that the parser could not read as a declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BadDecl {
    /// Where the bad source starts.
    pub from: Pos,
    /// Just after the bad source.
    pub to: Pos,
}

/// An `import`, `const`, `type` or `var` declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GenDecl {
    /// The comment above the declaration.
    pub doc: Option<Id<CommentGroup>>,
    /// Where the keyword is.
    pub tok_pos: Pos,
    /// The keyword.
    pub tok: Token,
    /// Where the `(` is, if the specs are in parentheses.
    pub lparen: Pos,
    /// The specs, all of the kind the keyword asks for.
    pub specs: List<SpecId>,
    /// Where the `)` is, if there is a `(`.
    pub rparen: Pos,
}

/// A function or method declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FuncDecl {
    /// The comment above the declaration.
    pub doc: Option<Id<CommentGroup>>,
    /// The receiver of a method.
    pub recv: Option<Id<FieldList>>,
    /// The name.
    pub name: Id<Ident>,
    /// The signature, with the position of the `func` keyword.
    pub ty: Id<FuncType>,
    /// The body. A declaration of a function defined elsewhere has none.
    pub body: Option<Id<BlockStmt>>,
}

/// A source file: Go's `ast.File`.
///
/// Go's `File.Imports` is every [`ImportSpec`] of the tree, and its
/// `File.Comments` is every [`CommentGroup`], both in source order, which
/// is the order of their arenas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct File {
    /// The comment above the package clause.
    pub doc: Option<Id<CommentGroup>>,
    /// Where the `package` keyword is.
    pub package_pos: Pos,
    /// The package name. Only the file the parser gives up on has none.
    pub name: Option<Id<Ident>>,
    /// The declarations.
    pub decls: List<DeclId>,
    /// The start of the file.
    pub start: Pos,
    /// The end of the file.
    pub end: Pos,
}
