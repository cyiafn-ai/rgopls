//! The tree: one arena for each kind of node, and the lists nodes hold.

use super::id::{DeclId, ExprId, Id, List, MAX_NODES, SpecId, StmtId};
use super::pos::Pos;
use super::remap::{Mapper, Remap};
use super::{Node, decls as d, exprs as e, extent, stmts as s};

/// A type the tree keeps in an arena: a node, or an id in a list of ids.
pub trait Stored: Copy + Default {
    /// Every value of the type in `tree`, in the order the parser made
    /// them.
    fn all(tree: &Tree) -> &[Self];
}

/// The arena of a type that [`Tree::push`] adds to.
pub trait Arena: Stored {
    /// The arena of the type in `tree`.
    fn arena(tree: &mut Tree) -> &mut Vec<Self>;
}

/// An [`Arena`] whose nodes [`graft`](super::graft) can move to another
/// tree.
pub trait Placed: Arena + Remap {
    /// How many values of the type a tree held, by `lengths`.
    fn base(lengths: &Lengths) -> usize;
}

/// How many nodes of one kind a tree holds at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Capacity(usize);

impl Default for Capacity {
    fn default() -> Self {
        Self(MAX_NODES)
    }
}

/// Declares [`Tree`] with one arena for each type in the list.
macro_rules! arenas {
    ($($field:ident: $ty:ty,)+) => {
        /// The syntax tree of one Go source file.
        ///
        /// Every kind of node has its own arena, and a node names another by
        /// its index there, so a node is as small as its fields and the tree
        /// is a few dozen allocations whatever the size of the file. The tree
        /// holds positions and no text: names, literals and comments are read
        /// from the source the tree was parsed from.
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Tree {
            file: d::File,
            capacity: Capacity,
            full: bool,
            $($field: Vec<$ty>,)+
        }

        $(
            impl Stored for $ty {
                fn all(tree: &Tree) -> &[Self] {
                    &tree.$field
                }
            }

            impl Arena for $ty {
                fn arena(tree: &mut Tree) -> &mut Vec<Self> {
                    &mut tree.$field
                }
            }

            impl Placed for $ty {
                fn base(lengths: &Lengths) -> usize {
                    lengths.$field
                }
            }
        )+

        /// How many values each arena of a tree held.
        #[derive(Clone, Copy, Debug)]
        pub struct Lengths {
            $($field: usize,)+
        }

        /// How many values each arena of `tree` holds.
        pub const fn lengths(tree: &Tree) -> Lengths {
            Lengths { $($field: tree.$field.len(),)+ }
        }

        /// Adds every value of `from` to `into` in the same order, after
        /// `mapper` has seen its positions and children.
        pub fn append<M: Mapper>(into: &mut Tree, from: &Tree, mapper: &mut M) {
            $(for value in &from.$field {
                let mut value = *value;
                value.remap(mapper);
                into.push(value);
            })+
        }

        /// Gives the spare capacity of every arena of `tree` back.
        fn shrink(tree: &mut Tree) {
            $(tree.$field.shrink_to_fit();)+
        }

        /// The bytes that the arenas of `tree` hold on the heap.
        const fn heap_bytes(tree: &Tree) -> usize {
            0 $(+ tree.$field.capacity() * size_of::<$ty>())+
        }
    };
}

arenas! {
    bad_exprs: e::BadExpr,
    idents: e::Ident,
    ellipses: e::Ellipsis,
    basic_lits: e::BasicLit,
    func_lits: e::FuncLit,
    composite_lits: e::CompositeLit,
    paren_exprs: e::ParenExpr,
    selector_exprs: e::SelectorExpr,
    index_exprs: e::IndexExpr,
    index_list_exprs: e::IndexListExpr,
    slice_exprs: e::SliceExpr,
    type_assert_exprs: e::TypeAssertExpr,
    call_exprs: e::CallExpr,
    star_exprs: e::StarExpr,
    unary_exprs: e::UnaryExpr,
    binary_exprs: e::BinaryExpr,
    key_value_exprs: e::KeyValueExpr,
    array_types: e::ArrayType,
    struct_types: e::StructType,
    func_types: e::FuncType,
    interface_types: e::InterfaceType,
    map_types: e::MapType,
    chan_types: e::ChanType,
    bad_stmts: s::BadStmt,
    decl_stmts: s::DeclStmt,
    empty_stmts: s::EmptyStmt,
    labeled_stmts: s::LabeledStmt,
    expr_stmts: s::ExprStmt,
    send_stmts: s::SendStmt,
    inc_dec_stmts: s::IncDecStmt,
    assign_stmts: s::AssignStmt,
    go_stmts: s::GoStmt,
    defer_stmts: s::DeferStmt,
    return_stmts: s::ReturnStmt,
    branch_stmts: s::BranchStmt,
    block_stmts: s::BlockStmt,
    if_stmts: s::IfStmt,
    case_clauses: s::CaseClause,
    switch_stmts: s::SwitchStmt,
    type_switch_stmts: s::TypeSwitchStmt,
    comm_clauses: s::CommClause,
    select_stmts: s::SelectStmt,
    for_stmts: s::ForStmt,
    range_stmts: s::RangeStmt,
    import_specs: d::ImportSpec,
    value_specs: d::ValueSpec,
    type_specs: d::TypeSpec,
    bad_decls: d::BadDecl,
    gen_decls: d::GenDecl,
    func_decls: d::FuncDecl,
    fields: d::Field,
    field_lists: d::FieldList,
    comments: d::Comment,
    comment_groups: d::CommentGroup,
    expr_lists: ExprId,
    stmt_lists: StmtId,
    ident_lists: Id<e::Ident>,
    spec_lists: SpecId,
    decl_lists: DeclId,
}

impl Tree {
    /// The node `id` names. An id from another tree may name no node
    /// here, and then the answer is a node of zeros.
    #[must_use]
    pub fn get<T: Stored>(&self, id: Id<T>) -> T {
        let found = T::all(self).get(id.index());
        found.copied().unwrap_or_default()
    }

    /// The values of `list`.
    #[must_use]
    pub fn list<T: Stored>(&self, list: List<T>) -> &[T] {
        list.of(T::all(self))
    }

    /// Every value of one type, in source order for the types whose nodes
    /// cannot hold one another: `tree.all::<ImportSpec>()` is Go's
    /// `File.Imports` and `tree.all::<CommentGroup>()` its `File.Comments`.
    #[must_use]
    pub fn all<T: Stored>(&self) -> &[T] {
        T::all(self)
    }

    /// The id of every value of one type, in the order of [`Self::all`].
    pub fn ids<T: Stored>(&self) -> impl Iterator<Item = Id<T>> + use<T> {
        (0..T::all(self).len()).map(Id::at)
    }

    /// The file node.
    #[must_use]
    pub const fn file(&self) -> d::File {
        self.file
    }

    /// Where `node` starts: Go's `Node.Pos`.
    #[must_use]
    pub fn pos<N: Into<Node>>(&self, node: N) -> Pos {
        extent::start(self, node.into())
    }

    /// Just after `node`: Go's `Node.End`.
    #[must_use]
    pub fn end<N: Into<Node>>(&self, node: N) -> Pos {
        extent::end(self, node.into())
    }

    /// The bytes the tree holds on the heap.
    #[must_use]
    pub const fn heap_bytes(&self) -> usize {
        heap_bytes(self)
    }

    /// Adds `node` and returns its id. A tree that already holds as many
    /// nodes of the kind as an id can name drops `node`, answers with the
    /// last node it has, and is full from then on.
    pub fn push<T: Arena>(&mut self, node: T) -> Id<T> {
        let capacity = self.capacity.0;
        let arena = T::arena(self);
        let index = arena.len();
        if index < capacity {
            arena.push(node);
            return Id::at(index);
        }
        self.full = true;
        Id::at(capacity.saturating_sub(1))
    }

    /// Lowers the number of nodes of one kind the tree holds to `nodes`.
    pub(crate) fn limit(&mut self, nodes: usize) {
        self.capacity = Capacity(nodes.min(MAX_NODES));
    }

    /// Whether the tree has dropped a node for lack of room. Nothing may
    /// read a full tree.
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.full
    }

    /// Adds `items` in a row and returns the list of them.
    pub(crate) fn push_list<T: Arena>(&mut self, items: &[T]) -> List<T> {
        let arena = T::arena(self);
        let list = List::new(arena.len(), items.len());
        arena.extend_from_slice(items);
        list
    }

    /// Replaces the node `id` names.
    pub fn set<T: Arena>(&mut self, id: Id<T>, node: T) {
        if let Some(slot) = T::arena(self).get_mut(id.index()) {
            *slot = node;
        }
    }

    /// Replaces the file node.
    pub(crate) const fn set_file(&mut self, file: d::File) {
        self.file = file;
    }

    /// Sets the file node and gives spare capacity back.
    pub(crate) fn finish(&mut self, file: d::File) {
        self.file = file;
        shrink(self);
    }
}
