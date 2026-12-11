//! Which packages the checker checks so far.
//!
//! The checker is built in slices. A package that needs more than is
//! built gets no answer at all instead of a wrong one, by a rule on the
//! syntax that the recorder under `tools/gofixtures` applies too, so a
//! recorded answer is Go's full answer or the word `unbuilt`.

use std::error::Error;
use std::fmt;

use gosyntax::ast::{
    ArrayType, AssignStmt, BasicLit, BinaryExpr, BlockStmt, BranchStmt, CallExpr, ChanType,
    CompositeLit, Decl, DeclStmt, DeferStmt, Ellipsis, Expr, ExprId, ExprStmt, FieldList, ForStmt,
    FuncDecl, FuncLit, FuncType, GenDecl, GoStmt, Id, Ident, IfStmt, IncDecStmt, IndexExpr,
    IndexListExpr, InterfaceType, KeyValueExpr, MapType, Node, ParenExpr, ReturnStmt, SelectorExpr,
    SendStmt, SliceExpr, Spec, StarExpr, Stmt, StmtId, StructType, SwitchStmt, Tree,
    TypeAssertExpr, TypeSpec, UnaryExpr, children,
};
use gosyntax::token::Token;

use crate::signature::receiver_base;

/// Why a package is not checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unchecked {
    /// A file has syntax other than declarations of constants,
    /// variables and types, and of functions without type parameters
    /// whose bodies have no labels, `goto`, type switches, `select`
    /// or `range`, whose expressions are names, literals, function literals,
    /// parentheses, operators, conversions, selectors, composite
    /// literals, index and slice expressions, type assertions and
    /// types, or an interface type whose methods Go sorts in an order
    /// of its own.
    Syntax,
    /// The store has no room for another object, type or scope.
    Full,
    /// Constants refer to one another 250,128 levels deep, or two
    /// aliases hold each other without end, where Go's stack overflows,
    /// or the system gave no thread to go on in past the first 128
    /// levels.
    Deep,
}

impl fmt::Display for Unchecked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Syntax => "the package has syntax that the checker does not check yet",
            Self::Full => "the store of types is full",
            Self::Deep => "the package is nested too deep",
        })
    }
}

impl Error for Unchecked {}

/// An expression by its kind, as far as the checker checks the kind.
#[derive(Clone, Copy, Debug)]
pub enum Built {
    /// Source that the parser could not read.
    Bad,
    /// A name.
    Ident(Id<Ident>),
    /// A literal of a basic type.
    BasicLit(Id<BasicLit>),
    /// An expression in parentheses.
    Paren(Id<ParenExpr>),
    /// An operator and its operand.
    Unary(Id<UnaryExpr>),
    /// Two operands and their operator.
    Binary(Id<BinaryExpr>),
    /// A pointer type or what a pointer points to.
    Star(Id<StarExpr>),
    /// A call or a conversion.
    Call(Id<CallExpr>),
    /// `x.f`.
    Selector(Id<SelectorExpr>),
    /// `x[i]`.
    Index(Id<IndexExpr>),
    /// `x[i, j]`, with two indices or more.
    IndexList(Id<IndexListExpr>),
    /// `x[i:j]` or `x[i:j:k]`.
    Slice(Id<SliceExpr>),
    /// `x.(T)`, or `x.(type)`.
    TypeAssert(Id<TypeAssertExpr>),
    /// `T{..}`, or `{..}` inside one.
    Composite(Id<CompositeLit>),
    /// `key: value` in a composite literal.
    KeyValue(Id<KeyValueExpr>),
    /// `[n]T`, `[]T` or `[...]T`.
    Array(Id<ArrayType>),
    /// `map[K]V`.
    Map(Id<MapType>),
    /// `chan T`, `chan<- T` or `<-chan T`.
    Chan(Id<ChanType>),
    /// `struct { .. }`.
    Struct(Id<StructType>),
    /// `func(..) ..`.
    Func(Id<FuncType>),
    /// `interface { .. }`.
    Interface(Id<InterfaceType>),
    /// `...`: the length of an array, or before the type of the
    /// last parameter.
    Ellipsis(Id<Ellipsis>),
    /// `func(..) .. { .. }`.
    FuncLit(Id<FuncLit>),
}

/// The kind of the expression `x`.
pub const fn kind(x: ExprId) -> Built {
    match x.kind() {
        Expr::Bad(_) => Built::Bad,
        Expr::Ident(id) => Built::Ident(id),
        Expr::BasicLit(id) => Built::BasicLit(id),
        Expr::Paren(id) => Built::Paren(id),
        Expr::Unary(id) => Built::Unary(id),
        Expr::Binary(id) => Built::Binary(id),
        Expr::Star(id) => Built::Star(id),
        Expr::Call(id) => Built::Call(id),
        Expr::Selector(id) => Built::Selector(id),
        Expr::CompositeLit(id) => Built::Composite(id),
        Expr::KeyValue(id) => Built::KeyValue(id),
        Expr::ArrayType(id) => Built::Array(id),
        Expr::MapType(id) => Built::Map(id),
        Expr::ChanType(id) => Built::Chan(id),
        Expr::StructType(id) => Built::Struct(id),
        Expr::FuncType(id) => Built::Func(id),
        Expr::InterfaceType(id) => Built::Interface(id),
        Expr::Ellipsis(id) => Built::Ellipsis(id),
        Expr::Index(id) => Built::Index(id),
        Expr::IndexList(id) => Built::IndexList(id),
        Expr::Slice(id) => Built::Slice(id),
        Expr::TypeAssert(id) => Built::TypeAssert(id),
        Expr::FuncLit(id) => Built::FuncLit(id),
    }
}

/// Up to how many items Go's sort leaves two that are equal in their
/// order: `maxInsertion` of its `pdqsort`.
const SORTED_IN_ORDER: usize = 12;

/// Whether the methods of the interface type `written` stay in an
/// order that the checker knows when Go sorts them by name: there
/// are no more than 12, or no two have one name.
///
/// Go reports the second of two methods of one name, and its sort
/// decides which that is. For more than 12 it is not the order of
/// the source.
fn sortable(tree: &Tree, src: &[u8], written: Id<InterfaceType>) -> bool {
    let list: FieldList = tree.get(tree.get(written).methods);
    let methods = tree.list(list.list).iter();
    let methods = methods.flat_map(|field| tree.list(field.names));
    let mut names: Vec<_> = methods.map(|&name| tree.get(name).name(src)).collect();
    names.retain(|name| **name != *b"_");
    if names.len() <= SORTED_IN_ORDER {
        return true;
    }
    names.sort_unstable();
    names.windows(2).all(|pair| pair.first() != pair.last())
}

/// A statement by its kind, as far as the kind is checked.
#[derive(Clone, Copy, Debug)]
pub enum Straight {
    /// A bad or an empty statement, which says nothing.
    Nothing,
    /// A declaration.
    Decl(Id<DeclStmt>),
    /// An expression.
    Expr(Id<ExprStmt>),
    /// `ch <- v`.
    Send(Id<SendStmt>),
    /// `x++` or `x--`.
    IncDec(Id<IncDecStmt>),
    /// An assignment or a short variable declaration.
    Assign(Id<AssignStmt>),
    /// `go f()`.
    Go(Id<GoStmt>),
    /// `defer f()`.
    Defer(Id<DeferStmt>),
    /// `return`.
    Return(Id<ReturnStmt>),
    /// A block.
    Block(Id<BlockStmt>),
    /// `if`.
    If(Id<IfStmt>),
    /// An expression switch.
    Switch(Id<SwitchStmt>),
    /// `for` without `range`.
    For(Id<ForStmt>),
    /// `break`, `continue`, `goto` or `fallthrough`.
    Branch(Id<BranchStmt>),
    /// A kind that is not checked yet: a label, a type switch,
    /// `select`, `range`, or a clause, which only its statement
    /// checks.
    Other,
}

/// The kind of the statement `s`.
pub const fn straight(s: StmtId) -> Straight {
    match s.kind() {
        Stmt::Bad(_) | Stmt::Empty(_) => Straight::Nothing,
        Stmt::Decl(id) => Straight::Decl(id),
        Stmt::Expr(id) => Straight::Expr(id),
        Stmt::Send(id) => Straight::Send(id),
        Stmt::IncDec(id) => Straight::IncDec(id),
        Stmt::Assign(id) => Straight::Assign(id),
        Stmt::Go(id) => Straight::Go(id),
        Stmt::Defer(id) => Straight::Defer(id),
        Stmt::Return(id) => Straight::Return(id),
        Stmt::Block(id) => Straight::Block(id),
        Stmt::If(id) => Straight::If(id),
        Stmt::Switch(id) => Straight::Switch(id),
        Stmt::For(id) => Straight::For(id),
        Stmt::Branch(id) => Straight::Branch(id),
        Stmt::Labeled(_)
        | Stmt::Case(_)
        | Stmt::TypeSwitch(_)
        | Stmt::Comm(_)
        | Stmt::Select(_)
        | Stmt::Range(_) => Straight::Other,
    }
}

/// Whether the checker checks a statement of this kind: no label,
/// no `goto`, no type switch, `select` or `range`. A `case` clause is
/// one of an expression switch then.
fn stmt_built(tree: &Tree, s: StmtId) -> bool {
    if let Stmt::Case(_) = s.kind() {
        return true;
    }
    match straight(s) {
        Straight::Other => false,
        Straight::Branch(id) => {
            let branch: BranchStmt = tree.get(id);
            branch.label.is_none() && branch.tok != Token::Goto
        }
        Straight::Nothing
        | Straight::If(_)
        | Straight::Switch(_)
        | Straight::For(_)
        | Straight::Decl(_)
        | Straight::Expr(_)
        | Straight::Send(_)
        | Straight::IncDec(_)
        | Straight::Assign(_)
        | Straight::Go(_)
        | Straight::Defer(_)
        | Straight::Return(_)
        | Straight::Block(_) => true,
    }
}

/// Whether the checker checks a node of this kind.
fn is_built(tree: &Tree, src: &[u8], node: Node) -> bool {
    match node {
        // Only a struct type and a function type that are built
        // lead to a field.
        Node::File
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::Field(_)
        | Node::FieldList(_) => true,
        Node::Spec(spec) => match spec.kind() {
            Spec::Value(_) => true,
            Spec::Type(spec) => tree.get::<TypeSpec>(spec).type_params.is_none(),
            Spec::Import(_) => false,
        },
        Node::Decl(decl) => match decl.kind() {
            Decl::Bad(_) => true,
            Decl::Gen(decl) => {
                let tok = tree.get::<GenDecl>(decl).tok;
                matches!(tok, Token::Const | Token::Var | Token::Type)
            }
            // A receiver with type arguments declares type parameters.
            Decl::Func(decl) => {
                let decl: FuncDecl = tree.get(decl);
                let recv = decl
                    .recv
                    .map(|list| tree.list(tree.get::<FieldList>(list).list));
                let generic = recv.and_then(<[_]>::first).is_some_and(|field| {
                    let base = receiver_base(tree, field.ty).0;
                    matches!(kind(base), Built::Index(_) | Built::IndexList(_))
                });
                tree.get::<FuncType>(decl.ty).type_params.is_none() && !generic
            }
        },
        // The parser gives a function type that is an expression no
        // type parameters.
        Node::Expr(x) => {
            if let Built::Interface(written) = kind(x) {
                sortable(tree, src, written)
            } else {
                true
            }
        }
        Node::Stmt(stmt) => stmt_built(tree, stmt),
    }
}

/// Whether every node of the file `tree` of the text `src` is of a
/// kind that the checker checks.
pub fn built(tree: &Tree, src: &[u8]) -> bool {
    let mut todo = vec![Node::File];
    while let Some(node) = todo.pop() {
        if !is_built(tree, src, node) {
            return false;
        }
        children(tree, node, &mut todo);
    }
    true
}
