//! Which packages the checker checks so far.
//!
//! The checker is built in slices. A package that needs more than is
//! built gets no answer at all instead of a wrong one, by a rule on the
//! syntax that the recorder under `tools/gofixtures` applies too, so a
//! recorded answer is Go's full answer or the word `unbuilt`.

use std::error::Error;
use std::fmt;

use gosyntax::ast::{
    ArrayType, BasicLit, BinaryExpr, CallExpr, ChanType, CompositeLit, Decl, Ellipsis, Expr,
    ExprId, FieldList, FuncDecl, FuncLit, FuncType, GenDecl, Id, Ident, ImportSpec, IndexExpr,
    IndexListExpr, InterfaceType, KeyValueExpr, MapType, Node, ParenExpr, SelectorExpr, SliceExpr,
    Spec, StarExpr, StructType, Tree, TypeAssertExpr, TypeSpec, UnaryExpr, children,
};
use gosyntax::literal::unquote_bytes;
use gosyntax::token::Token;

use crate::signature::receiver_base;

/// Why a package is not checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unchecked {
    /// A file imports `C`, or has a function with type parameters, a
    /// receiver with type arguments, type arguments for a generic
    /// alias, a type parameter named in the length of an array, or an
    /// interface type whose methods Go sorts in an order of its own.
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

/// The import path whose package is not built: the `C` of cgo.
const NOT_IMPORTED: &[u8] = b"C";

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

/// Whether the checker checks a node of this kind.
fn is_built(tree: &Tree, src: &[u8], node: Node) -> bool {
    match node {
        // Only a struct type and a function type that are built
        // lead to a field.
        Node::File
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Stmt(_) => true,
        Node::Spec(spec) => match spec.kind() {
            Spec::Value(_) | Spec::Type(_) => true,
            Spec::Import(spec) => {
                let path = tree.get(tree.get::<ImportSpec>(spec).path).value(src);
                !unquote_bytes(&path).is_ok_and(|path| *path == *NOT_IMPORTED)
            }
        },
        Node::Decl(decl) => match decl.kind() {
            Decl::Bad(_) => true,
            Decl::Gen(decl) => {
                let tok = tree.get::<GenDecl>(decl).tok;
                matches!(tok, Token::Const | Token::Var | Token::Type | Token::Import)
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
    }
}

/// What a walk through a part of the tree looks at.
#[derive(Clone, Copy)]
enum Walk {
    /// The kind of every node of the file.
    Kinds,
    /// The array types inside a generic type declaration.
    Lengths(Id<TypeSpec>),
    /// The names in the length of an array type inside the generic
    /// type declaration.
    Names(Id<TypeSpec>),
}

/// The names of the type parameters of the type declaration `spec`.
fn param_names<'a>(tree: &Tree, src: &'a [u8], spec: Id<TypeSpec>) -> Vec<&'a [u8]> {
    let Some(list) = tree.get(spec).type_params else {
        return Vec::new();
    };
    let fields = tree.list(tree.get::<FieldList>(list).list).iter();
    let names = fields.flat_map(|field| tree.list(field.names));
    names.map(|&name| tree.get(name).name(src)).collect()
}

/// The generic type declaration that `node` is, if it is one.
fn generic_spec(tree: &Tree, node: Node) -> Option<Id<TypeSpec>> {
    let Node::Spec(spec) = node else {
        return None;
    };
    let Spec::Type(spec) = spec.kind() else {
        return None;
    };
    tree.get(spec).type_params.map(|_| spec)
}

/// The length of the array type that `node` is, if the length is more
/// than a name.
fn long_length(tree: &Tree, node: Node) -> Option<ExprId> {
    let Node::Expr(x) = node else {
        return None;
    };
    let Built::Array(array) = kind(x) else {
        return None;
    };
    let len = tree.get::<ArrayType>(array).len?;
    (!matches!(kind(len), Built::Ident(_))).then_some(len)
}

/// What a walk makes of a node.
enum Seen {
    /// The checker does not check the file.
    Unbuilt,
    /// Nothing.
    Fine,
    /// A walk to do later.
    Later(Node, Walk),
}

/// What the walk `walk` makes of `node`. `names` are the type
/// parameters of the declaration of a walk through names.
fn seen(tree: &Tree, src: &[u8], node: Node, walk: Walk, names: &[&[u8]]) -> Seen {
    let later = match walk {
        Walk::Kinds if !is_built(tree, src, node) => return Seen::Unbuilt,
        Walk::Kinds => generic_spec(tree, node).map(|spec| (node, Walk::Lengths(spec))),
        Walk::Lengths(spec) => {
            long_length(tree, node).map(|len| (Node::Expr(len), Walk::Names(spec)))
        }
        Walk::Names(_) => {
            let is_param =
                |x| matches!(kind(x), Built::Ident(id) if names.contains(&tree.get(id).name(src)));
            if matches!(node, Node::Expr(x) if is_param(x)) {
                return Seen::Unbuilt;
            }
            None
        }
    };
    later.map_or(Seen::Fine, |(root, walk)| Seen::Later(root, walk))
}

/// Whether every node of the file `tree` of the text `src` is of a
/// kind that the checker checks, and no length of an array type
/// inside a generic type declaration has the name of one of its type
/// parameters in it, unless the length is that name alone: only there
/// can an expression have a value whose type is a type parameter,
/// which the checker does not check yet.
///
/// The walks through the declarations and the lengths are put off and
/// done by the one loop, which does not call itself: the compiler
/// builds the steps through the tree into it only then, and a file
/// without generic types pays one test for each node.
pub fn built(tree: &Tree, src: &[u8]) -> bool {
    let mut walks = vec![(Node::File, Walk::Kinds)];
    let mut todo = Vec::new();
    while let Some((root, walk)) = walks.pop() {
        let names = match walk {
            Walk::Names(spec) => param_names(tree, src, spec),
            Walk::Kinds | Walk::Lengths(_) => Vec::new(),
        };
        todo.push(root);
        while let Some(node) = todo.pop() {
            match seen(tree, src, node, walk, &names) {
                Seen::Unbuilt => return false,
                Seen::Fine => {}
                Seen::Later(root, walk) => walks.push((root, walk)),
            }
            children(tree, node, &mut todo);
        }
    }
    true
}
