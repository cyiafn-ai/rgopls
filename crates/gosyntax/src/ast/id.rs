//! How one node of the tree names another: typed indexes into the arenas.

use std::marker::PhantomData;
use std::num::NonZeroU32;

use super::remap::Child;
use super::tree::Lengths;
use super::{Node, Tree, decls as d, exprs as e, stmts as s};

/// The node of type `T` at one index of the tree's arena for `T`.
///
/// It is four bytes, and an `Option` of it is four bytes too.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Id<T> {
    /// The index, plus one.
    raw: NonZeroU32,
    node: PhantomData<T>,
}

impl<T> Id<T> {
    /// The id of the node at `index`.
    pub(crate) fn at(index: usize) -> Self {
        let raw = u32::try_from(index).ok().and_then(|at| at.checked_add(1));
        Self::from_raw(raw.and_then(NonZeroU32::new).unwrap_or(NonZeroU32::MAX))
    }

    const fn from_raw(raw: NonZeroU32) -> Self {
        let node = PhantomData;
        Self { raw, node }
    }

    /// The index of the node in its arena.
    #[must_use]
    pub fn index(self) -> usize {
        usize::try_from(self.raw.get() - 1).unwrap_or(usize::MAX)
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

/// The first node of the arena. [`super::Tree::get`] answers an id that is
/// not in the tree with a default node, and that node needs ids to hold.
impl<T> Default for Id<T> {
    fn default() -> Self {
        Self::from_raw(NonZeroU32::MIN)
    }
}

/// Some values of type `T` in a row in the tree's arena for `T`.
#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub struct List<T> {
    start: u32,
    len: u32,
    item: PhantomData<T>,
}

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for List<T> {}

impl<T> List<T> {
    /// The `len` values from the index `start`.
    pub(crate) fn new(start: usize, len: usize) -> Self {
        Self {
            start: u32::try_from(start).unwrap_or(u32::MAX),
            len: u32::try_from(len).unwrap_or(0),
            item: PhantomData,
        }
    }

    /// How many values the list has.
    #[must_use]
    pub fn len(self) -> usize {
        usize::try_from(self.len).unwrap_or(0)
    }

    /// Whether the list has no values.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The id of the value at `index` of the list.
    #[must_use]
    pub fn id(self, index: usize) -> Id<T> {
        Id::at(self.first() + index)
    }

    /// The values of the list in `arena`.
    pub(crate) fn of(self, arena: &[T]) -> &[T] {
        let start = self.first();
        arena.get(start..start + self.len()).unwrap_or_default()
    }

    /// The same list after its arena was added to one that held `base`
    /// values.
    pub(crate) fn after(self, base: usize) -> Self {
        Self::new(self.first() + base, self.len())
    }

    fn first(self) -> usize {
        usize::try_from(self.start).unwrap_or(usize::MAX)
    }
}

/// How many low bits of a tagged id say which kind of node it names.
const TAG_BITS: u32 = 5;
/// How many nodes of one kind an id with a tag can name.
pub const MAX_NODES: usize = (1 << (u32::BITS - TAG_BITS)) - 1;
const TAG_MASK: u32 = (1 << TAG_BITS) - 1;

/// The raw value of `id` with `tag` in its low bits.
///
/// An index needs the 27 bits that are left, and the tree holds no more
/// than [`MAX_NODES`] nodes of one kind.
const fn pack<T>(id: Id<T>, tag: u32) -> NonZeroU32 {
    match NonZeroU32::new((id.raw.get() << TAG_BITS) | tag) {
        Some(packed) => packed,
        None => NonZeroU32::MAX,
    }
}

/// The id that [`pack`] put in `packed`.
const fn unpack<T>(packed: NonZeroU32) -> Id<T> {
    match NonZeroU32::new(packed.get() >> TAG_BITS) {
        Some(raw) => Id::from_raw(raw),
        None => Id::from_raw(NonZeroU32::MIN),
    }
}

/// Declares an id that names a node of one of several kinds, and the enum
/// that says which. The id is four bytes: the [`Id`] and a tag.
macro_rules! tagged_id {
    (
        $(#[$id_doc:meta])*
        $id:ident in Node::$wrap:ident,
        $(#[$kind_doc:meta])*
        $kind:ident {
            $(#[$first_doc:meta])*
            $first:ident($first_node:ty),
            $($(#[$doc:meta])* $variant:ident($node:ty) = $tag:literal,)+
        }
    ) => {
        $(#[$id_doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $id(NonZeroU32);

        $(#[$kind_doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $kind {
            $(#[$first_doc])*
            $first(Id<$first_node>),
            $($(#[$doc])* $variant(Id<$node>),)+
        }

        impl $id {
            /// Which kind of node this is, with its id in the arena of
            /// that kind.
            #[must_use]
            pub const fn kind(self) -> $kind {
                match self.0.get() & TAG_MASK {
                    $($tag => $kind::$variant(unpack(self.0)),)+
                    _ => $kind::$first(unpack(self.0)),
                }
            }

            /// The number of its kind among the kinds, from 0 in the
            /// order they are declared.
            #[must_use]
            pub fn tag(self) -> usize {
                usize::try_from(self.0.get() & TAG_MASK).unwrap_or(0)
            }

            /// The index of the node in the arena of its kind.
            #[must_use]
            pub fn index(self) -> usize {
                unpack::<$first_node>(self.0).index()
            }

            /// How many nodes of each kind `tree` holds, in the order
            /// of [`Self::tag`].
            #[must_use]
            pub fn counts(tree: &Tree) -> Vec<usize> {
                vec![
                    tree.all::<$first_node>().len(),
                    $(tree.all::<$node>().len(),)+
                ]
            }
        }

        impl Default for $id {
            fn default() -> Self {
                Self::from(Id::<$first_node>::default())
            }
        }

        impl From<Id<$first_node>> for $id {
            fn from(id: Id<$first_node>) -> Self {
                Self(pack(id, 0))
            }
        }

        $(impl From<Id<$node>> for $id {
            fn from(id: Id<$node>) -> Self {
                Self(pack(id, $tag))
            }
        })+

        impl From<$id> for Node {
            fn from(id: $id) -> Self {
                Self::$wrap(id)
            }
        }

        impl From<Id<$first_node>> for Node {
            fn from(id: Id<$first_node>) -> Self {
                Self::$wrap(id.into())
            }
        }

        $(impl From<Id<$node>> for Node {
            fn from(id: Id<$node>) -> Self {
                Self::$wrap(id.into())
            }
        })+

        impl TryFrom<Node> for $id {
            type Error = Node;

            fn try_from(node: Node) -> Result<Self, Node> {
                if let Node::$wrap(id) = node {
                    return Ok(id);
                }
                Err(node)
            }
        }

        impl TryFrom<Node> for Id<$first_node> {
            type Error = Node;

            fn try_from(node: Node) -> Result<Self, Node> {
                if let Node::$wrap(id) = node
                    && let $kind::$first(typed) = id.kind()
                {
                    return Ok(typed);
                }
                Err(node)
            }
        }

        $(impl TryFrom<Node> for Id<$node> {
            type Error = Node;

            fn try_from(node: Node) -> Result<Self, Node> {
                if let Node::$wrap(id) = node
                    && let $kind::$variant(typed) = id.kind()
                {
                    return Ok(typed);
                }
                Err(node)
            }
        })+

        impl Child for $id {
            fn rebased(self, lengths: &Lengths) -> Self {
                match self.kind() {
                    $kind::$first(id) => id.rebased(lengths).into(),
                    $($kind::$variant(id) => id.rebased(lengths).into(),)+
                }
            }
        }
    };
}

tagged_id! {
    /// An expression or a type: Go's `ast.Expr`.
    ExprId in Node::Expr,
    /// The kinds of expression and type.
    Expr {
        /// Source that should have been an expression.
        Bad(e::BadExpr),
        /// An identifier.
        Ident(e::Ident) = 1,
        /// `...` in a parameter list or an array type.
        Ellipsis(e::Ellipsis) = 2,
        /// A number, character or string literal.
        BasicLit(e::BasicLit) = 3,
        /// A function literal.
        FuncLit(e::FuncLit) = 4,
        /// A composite literal.
        CompositeLit(e::CompositeLit) = 5,
        /// An expression in parentheses.
        Paren(e::ParenExpr) = 6,
        /// `x.sel`.
        Selector(e::SelectorExpr) = 7,
        /// `x[index]`.
        Index(e::IndexExpr) = 8,
        /// `x[a, b]`.
        IndexList(e::IndexListExpr) = 9,
        /// `x[low:high:max]`.
        Slice(e::SliceExpr) = 10,
        /// `x.(T)`.
        TypeAssert(e::TypeAssertExpr) = 11,
        /// A call or a conversion.
        Call(e::CallExpr) = 12,
        /// `*x`.
        Star(e::StarExpr) = 13,
        /// A unary operation.
        Unary(e::UnaryExpr) = 14,
        /// A binary operation.
        Binary(e::BinaryExpr) = 15,
        /// `key: value` in a composite literal.
        KeyValue(e::KeyValueExpr) = 16,
        /// An array or slice type.
        ArrayType(e::ArrayType) = 17,
        /// A struct type.
        StructType(e::StructType) = 18,
        /// A function type.
        FuncType(e::FuncType) = 19,
        /// An interface type.
        InterfaceType(e::InterfaceType) = 20,
        /// A map type.
        MapType(e::MapType) = 21,
        /// A channel type.
        ChanType(e::ChanType) = 22,
    }
}

tagged_id! {
    /// A statement: Go's `ast.Stmt`.
    StmtId in Node::Stmt,
    /// The kinds of statement.
    Stmt {
        /// Source that should have been a statement.
        Bad(s::BadStmt),
        /// A declaration in a statement list.
        Decl(s::DeclStmt) = 1,
        /// An empty statement.
        Empty(s::EmptyStmt) = 2,
        /// A statement with a label.
        Labeled(s::LabeledStmt) = 3,
        /// An expression used as a statement.
        Expr(s::ExprStmt) = 4,
        /// `ch <- value`.
        Send(s::SendStmt) = 5,
        /// `x++` or `x--`.
        IncDec(s::IncDecStmt) = 6,
        /// An assignment or a short variable declaration.
        Assign(s::AssignStmt) = 7,
        /// A `go` statement.
        Go(s::GoStmt) = 8,
        /// A `defer` statement.
        Defer(s::DeferStmt) = 9,
        /// A `return` statement.
        Return(s::ReturnStmt) = 10,
        /// `break`, `continue`, `goto` or `fallthrough`.
        Branch(s::BranchStmt) = 11,
        /// A block in braces.
        Block(s::BlockStmt) = 12,
        /// An `if` statement.
        If(s::IfStmt) = 13,
        /// A `case` or `default` clause of a switch.
        Case(s::CaseClause) = 14,
        /// An expression switch.
        Switch(s::SwitchStmt) = 15,
        /// A type switch.
        TypeSwitch(s::TypeSwitchStmt) = 16,
        /// A `case` or `default` clause of a `select`.
        Comm(s::CommClause) = 17,
        /// A `select` statement.
        Select(s::SelectStmt) = 18,
        /// A `for` statement.
        For(s::ForStmt) = 19,
        /// A `for` statement with a `range` clause.
        Range(s::RangeStmt) = 20,
    }
}

tagged_id! {
    /// One line of an import, constant, variable or type declaration: Go's
    /// `ast.Spec`.
    SpecId in Node::Spec,
    /// The kinds of spec.
    Spec {
        /// One imported package.
        Import(d::ImportSpec),
        /// Constants or variables.
        Value(d::ValueSpec) = 1,
        /// One type.
        Type(d::TypeSpec) = 2,
    }
}

tagged_id! {
    /// A declaration: Go's `ast.Decl`.
    DeclId in Node::Decl,
    /// The kinds of declaration.
    Decl {
        /// Source that should have been a declaration.
        Bad(d::BadDecl),
        /// An `import`, `const`, `var` or `type` declaration.
        Gen(d::GenDecl) = 1,
        /// A function or method declaration.
        Func(d::FuncDecl) = 2,
    }
}
