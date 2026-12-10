//! Changing the positions and the children of nodes: [`graft`], which adds
//! the nodes of one tree to another, and [`replace`], Go's way of swapping
//! one child of a node for another.

use super::id::{Decl, DeclId, Expr, ExprId, Id, List, Spec, SpecId, Stmt, StmtId};
use super::pos::Pos;
use super::tree::{Arena as _, Lengths, Placed, append, lengths};
use super::{Ident, ImportSpec, Node, Tree};

/// What is shown the positions and the children of a node, each where it
/// may change it.
pub trait Mapper {
    /// A position.
    fn pos(&mut self, pos: &mut Pos);
    /// A child.
    fn child<C: Child>(&mut self, child: &mut C);
    /// A list of ids of children.
    fn list<C: Child + Placed>(&mut self, list: &mut List<C>);
    /// A list of children that are kept in their arena in a row.
    fn values<T: Placed>(&mut self, list: &mut List<T>)
    where
        Id<T>: Child;
}

/// A node, or an id in a list of ids, whose positions and children a
/// [`Mapper`] may change.
pub trait Remap {
    /// Shows `mapper` every position and child, in Go's order.
    fn remap<M: Mapper>(&mut self, mapper: &mut M);
}

/// An id of a child node.
pub trait Child: Copy + Into<Node> + TryFrom<Node> {
    /// The id of the same node after its tree was added to a tree whose
    /// arenas held `lengths` nodes.
    #[must_use]
    fn rebased(self, lengths: &Lengths) -> Self;
}

impl<T: Placed> Child for Id<T>
where
    Self: Into<Node> + TryFrom<Node>,
{
    fn rebased(self, lengths: &Lengths) -> Self {
        Self::at(self.index() + T::base(lengths))
    }
}

/// Implements [`Remap`] for the ids kept in lists of ids: the id is the
/// child.
macro_rules! remap_ids {
    ($($id:ty),+) => {
        $(impl Remap for $id {
            fn remap<M: Mapper>(&mut self, mapper: &mut M) {
                mapper.child(self);
            }
        })+
    };
}

remap_ids!(ExprId, StmtId, SpecId, DeclId, Id<Ident>);

/// The [`Mapper`] of [`graft`]: it moves every id past the nodes the
/// tree had, and every valid position by `place`.
struct Rebase<P> {
    lengths: Lengths,
    place: P,
}

impl<P: FnMut(Pos) -> Pos> Mapper for Rebase<P> {
    fn pos(&mut self, pos: &mut Pos) {
        if pos.is_valid() {
            *pos = (self.place)(*pos);
        }
    }

    fn child<C: Child>(&mut self, child: &mut C) {
        *child = child.rebased(&self.lengths);
    }

    fn list<C: Child + Placed>(&mut self, list: &mut List<C>) {
        *list = list.after(C::base(&self.lengths));
    }

    fn values<T: Placed>(&mut self, list: &mut List<T>)
    where
        Id<T>: Child,
    {
        *list = list.after(T::base(&self.lengths));
    }
}

/// Adds every node of `from` to `into`, with each valid position moved by
/// `place`, and returns the id that `root` has in `into`.
///
/// This is how gopls puts a statement it parsed on its own into a file,
/// with Go's `offsetPositions`.
/// The nodes of `from` that `root` does not hold are added too, out of
/// reach of anything in `into`, except imports: `into` keeps its own
/// imports alone, so that they stay Go's `File.Imports`. The answer is
/// `None` if `into` has no room for the nodes, and then it must not be
/// read.
pub fn graft<P>(into: &mut Tree, from: &Tree, root: StmtId, place: P) -> Option<StmtId>
where
    P: FnMut(Pos) -> Pos,
{
    let lengths = lengths(into);
    let mut rebase = Rebase { lengths, place };
    append(into, from, &mut rebase);
    ImportSpec::arena(into).truncate(ImportSpec::base(&rebase.lengths));
    if into.is_full() {
        return None;
    }
    Some(root.rebased(&rebase.lengths))
}

/// The [`Mapper`] of [`replace`].
struct Replace<'tree> {
    tree: &'tree mut Tree,
    old: Node,
    new: Node,
    done: bool,
}

impl Replace<'_> {
    /// `new` in place of `child` if `child` is `old` and `new` can be
    /// there.
    fn swap<C: Child>(&mut self, child: &mut C) {
        if self.done || (*child).into() != self.old {
            return;
        }
        if let Ok(new) = C::try_from(self.new) {
            *child = new;
            self.done = true;
        }
    }
}

impl Mapper for Replace<'_> {
    fn pos(&mut self, _pos: &mut Pos) {}

    fn child<C: Child>(&mut self, child: &mut C) {
        self.swap(child);
    }

    fn list<C: Child + Placed>(&mut self, list: &mut List<C>) {
        for index in 0..list.len() {
            let id = list.id(index);
            let mut child = self.tree.get(id);
            self.swap(&mut child);
            self.tree.set(id, child);
        }
    }

    fn values<T: Placed>(&mut self, list: &mut List<T>)
    where
        Id<T>: Child,
    {
        for index in 0..list.len() {
            let (mut id, kept) = (list.id(index), list.id(index));
            self.swap(&mut id);
            if id.index() != kept.index() {
                let node = self.tree.get(id);
                self.tree.set(kept, node);
            }
        }
    }
}

/// Shows the node `id` to `replace` and keeps what it changed.
fn remap_in<T: Placed + Remap>(id: Id<T>, replace: &mut Replace<'_>) -> bool {
    let mut node = replace.tree.get(id);
    node.remap(replace);
    replace.tree.set(id, node);
    replace.done
}

/// Puts `new` where `parent` holds `old`, and says whether it did: Go's
/// `replaceNode` in gopls. Nothing changes where `parent` does not hold
/// `old`, or where a node of the kind of `new` cannot be.
pub fn replace(tree: &mut Tree, parent: Node, old: Node, new: Node) -> bool {
    let replace = &mut Replace {
        tree,
        old,
        new,
        done: false,
    };
    match parent {
        Node::Expr(id) => with_expr_id!(id, |typed| remap_in(typed, replace)),
        Node::Stmt(id) => with_stmt_id!(id, |typed| remap_in(typed, replace)),
        Node::Spec(id) => with_spec_id!(id, |typed| remap_in(typed, replace)),
        Node::Decl(id) => with_decl_id!(id, |typed| remap_in(typed, replace)),
        Node::Field(id) => remap_in(id, replace),
        Node::FieldList(id) => remap_in(id, replace),
        Node::Comment(id) => remap_in(id, replace),
        Node::CommentGroup(id) => remap_in(id, replace),
        Node::File => {
            let mut file = replace.tree.file();
            file.remap(replace);
            replace.tree.set_file(file);
            replace.done
        }
    }
}
