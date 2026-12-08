//! The expression and type nodes: Go's `ast.Expr` types, field for field.

use std::borrow::Cow;

use super::decls::FieldList;
use super::id::{ExprId, Id, List};
use super::pos::Pos;
use super::stmts::BlockStmt;
use crate::scanner::literal_text;
use crate::token::Token;

/// The bytes of `src` from `pos` to `end`, or nothing where `src` is too
/// short.
pub fn text(src: &[u8], pos: Pos, end: Pos) -> &[u8] {
    src.get(pos.offset()..end.offset()).unwrap_or_default()
}

/// Source that the parser could not read as an expression.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BadExpr {
    /// Where the bad source starts.
    pub from: Pos,
    /// Just after the bad source.
    pub to: Pos,
}

/// An identifier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ident {
    /// Where the name is.
    pub pos: Pos,
    /// How many bytes of the source the name is, or 0 for the name `_`
    /// that the parser puts where the source lacks an identifier.
    pub len: u32,
}

impl Ident {
    /// The name, which is in `src` unless the parser made it up.
    #[must_use]
    pub fn name(self, src: &[u8]) -> &[u8] {
        if self.len == 0 {
            b"_"
        } else {
            text(src, self.pos, self.pos.plus(self.len))
        }
    }

    /// Just after the name. A name the parser made up counts as one byte,
    /// as in Go.
    #[must_use]
    pub const fn end(self) -> Pos {
        self.pos.plus(if self.len == 0 { 1 } else { self.len })
    }
}

/// `...` before the type of a variadic parameter, or as the length of an
/// array type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ellipsis {
    /// Where the `...` is.
    pub ellipsis: Pos,
    /// The element type of a variadic parameter.
    pub elt: Option<ExprId>,
}

/// A literal of a basic type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BasicLit {
    /// Where the literal starts.
    pub pos: Pos,
    /// Just after the literal.
    pub end: Pos,
    /// [`Token::Int`], [`Token::Float`], [`Token::Imag`], [`Token::Char`]
    /// or [`Token::String`].
    pub kind: Token,
}

impl BasicLit {
    /// The literal as Go's `BasicLit.Value` has it: the source text, and
    /// for a raw string that text without its carriage returns.
    #[must_use]
    pub fn value(self, src: &[u8]) -> Cow<'_, [u8]> {
        literal_text(text(src, self.pos, self.end))
    }
}

/// A function literal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FuncLit {
    /// The signature.
    pub ty: Id<FuncType>,
    /// The body.
    pub body: Id<BlockStmt>,
}

/// A composite literal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CompositeLit {
    /// The type, which an element of an outer literal may leave out.
    pub ty: Option<ExprId>,
    /// Where the `{` is.
    pub lbrace: Pos,
    /// The elements.
    pub elts: List<ExprId>,
    /// Where the `}` is.
    pub rbrace: Pos,
}

/// An expression in parentheses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ParenExpr {
    /// Where the `(` is.
    pub lparen: Pos,
    /// The expression inside.
    pub x: ExprId,
    /// Where the `)` is.
    pub rparen: Pos,
}

/// An expression followed by a selector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SelectorExpr {
    /// The expression.
    pub x: ExprId,
    /// The field, method or package member selected.
    pub sel: Id<Ident>,
}

/// An expression followed by one index or one type argument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IndexExpr {
    /// The expression.
    pub x: ExprId,
    /// Where the `[` is.
    pub lbrack: Pos,
    /// The index or the type argument.
    pub index: ExprId,
    /// Where the `]` is.
    pub rbrack: Pos,
}

/// An expression followed by several type arguments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IndexListExpr {
    /// The expression.
    pub x: ExprId,
    /// Where the `[` is.
    pub lbrack: Pos,
    /// The type arguments.
    pub indices: List<ExprId>,
    /// Where the `]` is.
    pub rbrack: Pos,
}

/// An expression followed by slice indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SliceExpr {
    /// The expression.
    pub x: ExprId,
    /// Where the `[` is.
    pub lbrack: Pos,
    /// The start of the range.
    pub low: Option<ExprId>,
    /// The end of the range.
    pub high: Option<ExprId>,
    /// The capacity limit.
    pub max: Option<ExprId>,
    /// Whether two colons are present.
    pub slice3: bool,
    /// Where the `]` is.
    pub rbrack: Pos,
}

/// An expression followed by a type assertion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TypeAssertExpr {
    /// The expression.
    pub x: ExprId,
    /// Where the `(` is.
    pub lparen: Pos,
    /// The asserted type, or `None` for the `x.(type)` of a type switch.
    pub ty: Option<ExprId>,
    /// Where the `)` is.
    pub rparen: Pos,
}

/// An expression followed by an argument list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CallExpr {
    /// The function, or the type of a conversion.
    pub fun: ExprId,
    /// Where the `(` is.
    pub lparen: Pos,
    /// The arguments.
    pub args: List<ExprId>,
    /// Where the `...` after the last argument is, if there is one.
    pub ellipsis: Pos,
    /// Where the `)` is.
    pub rparen: Pos,
}

/// `*x`: a dereference or a pointer type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StarExpr {
    /// Where the `*` is.
    pub star: Pos,
    /// The operand.
    pub x: ExprId,
}

/// A unary operation. A unary `*` is a [`StarExpr`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct UnaryExpr {
    /// Where the operator is.
    pub op_pos: Pos,
    /// The operator.
    pub op: Token,
    /// The operand.
    pub x: ExprId,
}

/// A binary operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BinaryExpr {
    /// The left operand.
    pub x: ExprId,
    /// Where the operator is.
    pub op_pos: Pos,
    /// The operator.
    pub op: Token,
    /// The right operand.
    pub y: ExprId,
}

/// `key: value` in a composite literal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeyValueExpr {
    /// The key.
    pub key: ExprId,
    /// Where the `:` is.
    pub colon: Pos,
    /// The value.
    pub value: ExprId,
}

/// An array or slice type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ArrayType {
    /// Where the `[` is.
    pub lbrack: Pos,
    /// The length: an [`Ellipsis`] for `[...]T`, `None` for a slice type.
    pub len: Option<ExprId>,
    /// The element type.
    pub elt: ExprId,
}

/// A struct type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StructType {
    /// Where the `struct` keyword is.
    pub struct_pos: Pos,
    /// The field declarations.
    pub fields: Id<FieldList>,
}

/// A function type, and the signature of a function or method.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FuncType {
    /// Where the `func` keyword is. A method of an interface has none.
    pub func_pos: Pos,
    /// The type parameters.
    pub type_params: Option<Id<FieldList>>,
    /// The parameters.
    pub params: Id<FieldList>,
    /// The results.
    pub results: Option<Id<FieldList>>,
}

/// An interface type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InterfaceType {
    /// Where the `interface` keyword is.
    pub interface_pos: Pos,
    /// The methods, embedded types and type sets.
    pub methods: Id<FieldList>,
}

/// A map type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MapType {
    /// Where the `map` keyword is.
    pub map_pos: Pos,
    /// The key type.
    pub key: ExprId,
    /// The value type.
    pub value: ExprId,
}

/// The direction of a channel type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChanDir {
    /// `chan<- T`
    Send,
    /// `<-chan T`
    Recv,
    /// `chan T`
    #[default]
    Both,
}

/// A channel type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChanType {
    /// Where the `chan` keyword or the `<-` is, whichever comes first.
    pub begin: Pos,
    /// Where the `<-` is, if there is one.
    pub arrow: Pos,
    /// The direction.
    pub dir: ChanDir,
    /// The element type.
    pub value: ExprId,
}
