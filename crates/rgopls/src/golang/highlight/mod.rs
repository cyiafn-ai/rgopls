//! What an editor highlights for a selection in a Go file: gopls's
//! `golang.Highlight` (`internal/golang/highlight.go`) once it has
//! the package of the file.

mod flow;
mod ident;
mod printf;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use gocheck::FileInfo;
use gosyntax::ast::{
    BranchStmt, Decl, Expr, Id, Ident, ImportSpec, Node, Pos, Spec, Stmt, StmtId, Tree,
};
use gotypes::{ObjId, Store};
use protocol::{MapError, Range};

use self::flow::{branch, exits, looped, switched};
use self::ident::uses;
use self::printf::{formatted, printf};
use super::File;
use super::find::{innermost, inspect};

/// How a highlighted part is used: LSP's `DocumentHighlightKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Text that is neither read nor written.
    Text,
    /// A variable that is read.
    Read,
    /// A variable that is written.
    Write,
}

impl Kind {
    /// The number of the kind in the protocol, as its digit.
    #[must_use]
    pub const fn digit(self) -> char {
        match self {
            Self::Text => '1',
            Self::Read => '2',
            Self::Write => '3',
        }
    }
}

/// One highlighted part of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Highlight {
    /// Where it is.
    pub range: Range,
    /// How it is used there.
    pub kind: Kind,
}

/// Why a selection has no highlights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlit {
    /// A position of the selection is not in the file, in gopls's
    /// words.
    Position(MapError),
    /// A highlighted part has no range: a node of a broken tree that
    /// has no place in the file.
    Node,
}

/// The parts that are highlighted so far. Go keeps a map, in which
/// the first kind given to a part stays.
#[derive(Default)]
struct Marks {
    list: Vec<(Pos, Pos, Kind)>,
    seen: HashSet<(Pos, Pos)>,
}

impl Marks {
    /// Highlights the text from `start` up to `end`, unless it is
    /// highlighted already: gopls's `highlightRange`.
    fn part(&mut self, start: Pos, end: Pos, kind: Kind) {
        if self.seen.insert((start, end)) {
            self.list.push((start, end, kind));
        }
    }
}

/// A file with what the checker found in it.
struct Look<'a> {
    tree: &'a Tree,
    src: &'a [u8],
    info: &'a FileInfo,
    store: &'a Store,
    marks: Marks,
}

impl Look<'_> {
    /// Highlights `node`: gopls's `highlightNode`.
    fn node<N: Into<Node>>(&mut self, node: N, kind: Kind) {
        let node = node.into();
        self.marks
            .part(self.tree.pos(node), self.tree.end(node), kind);
    }

    /// The object an identifier declares or refers to: Go's
    /// `Info.ObjectOf`.
    fn object_of(&self, id: Id<Ident>) -> Option<ObjId> {
        let declared = self.info.def(id).and_then(gocheck::Declared::object);
        declared.or_else(|| self.info.use_of(id))
    }

    /// The object the label `label` declares, and none without a
    /// label: Go's `info.Defs[label]`.
    fn label_of(&self, label: Option<Id<Ident>>) -> Option<ObjId> {
        self.info.def(label?).and_then(gocheck::Declared::object)
    }

    /// Whether the branch `branch` has a label that refers to what
    /// `label` declares.
    fn goes_to(&self, branch: BranchStmt, label: Option<Id<Ident>>) -> bool {
        branch
            .label
            .is_some_and(|to| self.info.use_of(to) == self.label_of(label))
    }

    /// The label of the statement at `at` of `path`: the one of the
    /// labelled statement that holds it, if one does.
    fn label_at(&self, path: &[Node], at: usize) -> Option<Id<Ident>> {
        let around = at.checked_sub(1).and_then(|around| path.get(around));
        let Some(Node::Stmt(around)) = around else {
            return None;
        };
        if let Stmt::Labeled(labeled) = around.kind() {
            Some(self.tree.get(labeled).label)
        } else {
            None
        }
    }
}

/// Highlights what gopls highlights for the innermost node of `path`,
/// which holds the selection: its `highlightPath`.
fn along(look: &mut Look<'_>, path: &[Node]) {
    let Some((&node, around)) = path.split_last() else {
        return;
    };
    if let Node::Expr(x) = node {
        at_expr(look, path, x.kind(), around.last());
    } else if let Node::Decl(decl) = node {
        if matches!(decl.kind(), Decl::Func(_)) {
            exits(look, path);
        }
    } else if let Node::Stmt(stmt) = node {
        at_stmt(look, path, stmt);
    }
}

/// The part of [`along`] for an expression of the kind `kind` below
/// the node `around`: the path of an import, another literal, a name
/// or the type of a function.
fn at_expr(look: &mut Look<'_>, path: &[Node], kind: Expr, around: Option<&Node>) {
    if let Expr::BasicLit(_) = kind
        && let Some(Node::Spec(spec)) = around
        && let Spec::Import(spec) = spec.kind()
    {
        return import(look, spec);
    }
    if matches!(kind, Expr::BasicLit(_) | Expr::Ident(_) | Expr::FuncType(_)) {
        exits(look, path);
    }
    if let Expr::Ident(ident) = kind {
        uses(look, ident);
    }
}

/// The part of [`along`] for the statement `stmt`, the last node of
/// `path`: a `return`, a loop, a switch, or a `break` or `continue`.
fn at_stmt(look: &mut Look<'_>, path: &[Node], stmt: StmtId) {
    let kind = stmt.kind();
    let label = look.label_at(path, path.len().saturating_sub(1));
    if matches!(kind, Stmt::Return(_)) {
        exits(look, path);
    } else if matches!(kind, Stmt::For(_) | Stmt::Range(_)) {
        looped(look, stmt, label);
    } else if matches!(kind, Stmt::Switch(_) | Stmt::TypeSwitch(_)) {
        switched(look, stmt, label);
    } else if let Stmt::Branch(found) = kind {
        branch(look, path, look.tree.get(found));
    }
}

/// Highlights the import `spec` and the uses of its package name in
/// the file.
fn import(look: &mut Look<'_>, spec: Id<ImportSpec>) {
    look.node(Node::Spec(spec.into()), Kind::Text);
    let Some(name) = look.info.import(spec) else {
        return;
    };
    let (tree, info) = (look.tree, look.info);
    let mut used = Vec::new();
    inspect(tree, Node::File, |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
            && info.use_of(id) == Some(name)
        {
            used.push(id);
        }
        true
    });
    for id in used {
        look.node(Node::Expr(id.into()), Kind::Text);
    }
}

/// The highlights for the selection `selection` in `file`, in the
/// order of the text, where `info` is what the checker found in the
/// file and `store` holds its objects and types.
///
/// # Errors
///
/// When the selection is not in the file or a highlighted node has no
/// place in the file.
pub fn of(
    file: &File<'_>,
    info: &FileInfo,
    store: &Store,
    selection: Range,
) -> Result<Vec<Highlight>, Unlit> {
    let offsets = file.mapper().range_offsets(selection);
    let (start, end) = offsets.map_err(Unlit::Position)?;
    let pos = |offset: usize| Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), pos(start), pos(end));
    let mut look = Look {
        tree,
        src: file.src(),
        info,
        store,
        marks: Marks::default(),
    };
    // The calls around the selection, the innermost first.
    for node in path.iter().rev() {
        if let Node::Expr(x) = node
            && let Expr::Call(call) = x.kind()
            && let Some(found) = formatted(&look, tree.get(call))
        {
            printf(&mut look, &found, pos(start), pos(end));
        }
    }
    along(&mut look, &path);
    let ranged = |&(start, end, kind): &(Pos, Pos, Kind)| {
        let range = file.range(start, end).ok_or(Unlit::Node)?;
        Ok(Highlight { range, kind })
    };
    let mut found = look
        .marks
        .list
        .iter()
        .map(ranged)
        .collect::<Result<Vec<_>, _>>()?;
    found.sort_unstable();
    Ok(found)
}
