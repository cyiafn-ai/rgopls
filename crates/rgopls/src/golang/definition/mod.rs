//! Where a selection in a Go file leads: gopls's `golang.Definition`.
//!
//! This is `internal/golang/definition.go` as far as the file and
//! what the checker found in it say. The files of other packages, of
//! the built-ins and of assembly are read by `serve::definition`,
//! with what is here for each of them.

mod assembly;
pub mod builtin;
#[cfg(test)]
mod tests;

use gocheck::FileInfo;
use gosyntax::ast::{
    BranchStmt, CommentGroup, Decl, Expr, Id, Ident, ImportSpec, Node, Pos, Stmt, StmtId, Tree,
};
use gosyntax::literal::unquote_bytes;
use gosyntax::token::Token;
use gotypes::{ObjId, ObjKind, Store};
use protocol::{MapError, Position, Range};

pub use self::assembly::in_assembly;
use super::File;
use super::find::{function, innermost, inspect};
use super::objects;

/// What gopls reads besides the syntax and the types, which is not
/// built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unbuilt {
    /// A `//go:linkname` line.
    Linkname,
    /// A `//go:embed` line.
    Embed,
    /// A comment with a square bracket, which may hold a doc link.
    DocLink,
    /// A node of a mended tree that has no place in the file.
    Unplaced,
}

/// Where a selection leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// To the files of the package that an import declaration names
    /// by this path, which is empty where the path is no string.
    Import(String),
    /// To the package clause of the file that documents the package.
    Package,
    /// To a part of the file itself.
    Here(Range),
    /// To the declaration of an object.
    Object(ObjId),
    /// To the assembly of a function of this name, which is declared
    /// without a body.
    Assembly(String),
    /// Nowhere.
    Nothing,
    /// Nowhere, with gopls's error.
    Failed(&'static str),
    /// Somewhere that takes what is not built.
    Unbuilt(Unbuilt),
}

/// A file with what the checker found in it, and a selection.
struct Look<'a> {
    file: &'a File,
    tree: &'a Tree,
    info: &'a FileInfo,
    start: Pos,
    end: Pos,
}

impl Look<'_> {
    /// Whether the text from `from` up to `to` holds the selection:
    /// gopls's `NodeContains`.
    fn within(&self, from: Pos, to: Pos) -> bool {
        from <= self.start && self.end <= to
    }

    /// Whether the name `id` holds the selection.
    fn names(&self, id: Id<Ident>) -> bool {
        let name = self.tree.get(id);
        self.within(name.pos, name.end())
    }

    /// The text of the name `id`.
    fn text(&self, id: Id<Ident>) -> &[u8] {
        self.tree.get(id).name(self.file.src())
    }

    /// The part of the file from `from` up to `to` as a target.
    fn here(&self, from: Pos, to: Pos) -> Target {
        let range = self.file.range(from, to);
        range.map_or(Target::Unbuilt(Unbuilt::Unplaced), Target::Here)
    }

    /// The path of the last import whose path holds the selection:
    /// the first half of gopls's `importDefinition`.
    fn import(&self) -> Option<String> {
        let holds = |spec: &&ImportSpec| {
            let path = self.tree.get(spec.path);
            self.within(path.pos, path.end)
        };
        let spec = self.tree.all::<ImportSpec>().iter().rfind(holds)?;
        let written = self.tree.get(spec.path).value(self.file.src());
        let path = unquote_bytes(&written).unwrap_or_default();
        Some(String::from_utf8_lossy(&path).into_owned())
    }

    /// Where a `return` leads: to the results of the innermost
    /// function among `around`, if it has any.
    fn results(&self, around: &[Node]) -> Target {
        let mut innermost = around.iter().rev();
        let func = innermost.find_map(|&node| function(self.tree, node));
        let Some(results) = func.and_then(|(ty, _)| ty.results) else {
            return Target::Nothing;
        };
        let results = Node::FieldList(results);
        self.here(self.tree.pos(results), self.tree.end(results))
    }

    /// Where the `goto` to the label `label` leads: to the name of
    /// the labelled statement that declares what `label` means.
    fn label(&self, label: Option<Id<Ident>>) -> Target {
        let Some(object) = label.and_then(|label| self.info.use_of(label)) else {
            return Target::Failed("undefined label");
        };
        // The name of the labelled statement `node` that declares
        // the label.
        let declares = |node: Node| {
            let Node::Stmt(stmt) = node else {
                return None;
            };
            let Stmt::Labeled(labeled) = stmt.kind() else {
                return None;
            };
            let name = self.tree.get(labeled).label;
            let declared = self.info.def(name).and_then(gocheck::Declared::object);
            (declared == Some(object)).then_some(name)
        };
        let mut found = None;
        inspect(self.tree, Node::File, |node| {
            found = found.or_else(|| declares(node));
            found.is_none()
        });
        let Some(name) = found.map(|name| self.tree.get(name)) else {
            return Target::Unbuilt(Unbuilt::Unplaced);
        };
        self.here(name.pos, name.end())
    }

    /// Whether the statement at `at` of `path` is the one that the
    /// label `label` names: the statement of a labelled statement of
    /// that name.
    fn labelled(&self, path: &[Node], at: usize, label: Id<Ident>) -> bool {
        let around = at.checked_sub(1).and_then(|around| path.get(around));
        let Some(Node::Stmt(around)) = around else {
            return false;
        };
        let Stmt::Labeled(labeled) = around.kind() else {
            return false;
        };
        self.text(self.tree.get(labeled).label) == self.text(label)
    }

    /// Where the `break` or `continue` `branch`, the last node of
    /// `path`, leads: a `break` to the closing brace of the loop,
    /// switch or select it leaves, a `continue` to the `for` of its
    /// loop. With a label that means one, only the statement of that
    /// name counts. Nowhere without such a statement in the function
    /// of the branch, which is bad syntax.
    fn leaves(&self, path: &[Node], branch: BranchStmt) -> Target {
        let label = branch
            .label
            .filter(|&label| self.info.use_of(label).is_some());
        let leaving = branch.tok == Token::Break;
        for (at, &node) in path.iter().enumerate().rev() {
            if label.is_some_and(|label| !self.labelled(path, at, label)) {
                continue;
            }
            if function(self.tree, node).is_some() {
                break;
            }
            let Node::Stmt(stmt) = node else {
                continue;
            };
            let kind = stmt.kind();
            let looped = matches!(kind, Stmt::For(_) | Stmt::Range(_));
            let left = matches!(
                kind,
                Stmt::Switch(_) | Stmt::TypeSwitch(_) | Stmt::Select(_)
            );
            if leaving && (looped || left) {
                let end = self.tree.end(node);
                return self.here(end.minus(1), end);
            }
            if looped {
                let start = self.tree.pos(node);
                return self.here(start, start.plus(3));
            }
        }
        Target::Nothing
    }

    /// Where the statement `stmt`, the last node of `path`, leads by
    /// itself: a `return`, a `goto`, a `break` or a `continue`.
    fn jump(&self, path: &[Node], stmt: StmtId) -> Option<Target> {
        if matches!(stmt.kind(), Stmt::Return(_)) {
            return Some(self.results(path));
        }
        let Stmt::Branch(branch) = stmt.kind() else {
            return None;
        };
        let branch = self.tree.get(branch);
        if branch.tok == Token::Goto {
            Some(self.label(branch.label))
        } else if matches!(branch.tok, Token::Break | Token::Continue) {
            Some(self.leaves(path, branch))
        } else {
            None
        }
    }

    /// The name of the function that is declared without a body and
    /// whose name holds the selection.
    fn bodiless(&self) -> Option<Id<Ident>> {
        let mut decls = self.tree.list(self.tree.file().decls).iter();
        decls.find_map(|decl| {
            let Decl::Func(decl) = decl.kind() else {
                return None;
            };
            let decl = self.tree.get(decl);
            (decl.body.is_none() && self.names(decl.name)).then_some(decl.name)
        })
    }

    /// Where the object at the innermost node of `path` leads: the
    /// general case of gopls's `Definition`.
    fn object(&self, store: &Store, path: &[Node]) -> Target {
        let Ok((found, Node::Expr(named))) = objects::at(self.tree, self.info, path) else {
            return Target::Nothing;
        };
        let (Some(&first), Expr::Ident(id)) = (found.first(), named.kind()) else {
            return Target::Nothing;
        };
        let mut object = first;
        // An embedded field leads to its type, which its name uses.
        let kind = store.objects.get(object).map(|object| object.kind);
        if let Some(ObjKind::Var { embedded: true, .. }) = kind
            && let Some(type_name) = self.info.use_of(id)
        {
            object = type_name;
        }
        self.bodiless().map_or(Target::Object(object), |name| {
            Target::Assembly(String::from_utf8_lossy(self.text(name)).into_owned())
        })
    }
}

/// What is not built of the line and the comment of the selection
/// `selection` of `file`, which is the text from `start` up to `end`,
/// if anything: gopls looks for a linkname directive, an embed
/// directive and a doc link there, for a definition and for a hover.
pub(in crate::golang) fn beside_syntax(
    file: &File,
    selection: Range,
    start: Pos,
    end: Pos,
) -> Option<Unbuilt> {
    let line = selection.start.line;
    let starts = |line: u32| {
        let position = Position { line, character: 0 };
        file.offset_of(position).ok()
    };
    let bounds = starts(line).zip(line.checked_add(1).and_then(starts));
    let text = bounds.and_then(|(from, to)| file.src().get(from..to));
    if selection.end.line == line
        && let Some(text) = text
    {
        if text.starts_with(b"//go:linkname") {
            return Some(Unbuilt::Linkname);
        }
        if text.starts_with(b"//go:embed") {
            return Some(Unbuilt::Embed);
        }
    }
    let (src, tree) = (file.src(), file.tree());
    let bracketed = |group: &&CommentGroup| {
        let comments = tree.list(group.list);
        let (Some(first), Some(last)) = (comments.first(), comments.last()) else {
            return false;
        };
        first.slash <= start
            && end <= last.end.minus(last.carriage_returns)
            && comments
                .iter()
                .any(|comment| comment.text(src).contains(&b'['))
    };
    let mut groups = tree.all::<CommentGroup>().iter();
    groups.find(bracketed).map(|_| Unbuilt::DocLink)
}

/// Where the selection `selection` in `file` leads, where `info` is
/// what the checker found in the file and `store` holds its objects.
///
/// # Errors
///
/// gopls's, when the selection is not in the file.
pub fn of(
    file: &File,
    info: &FileInfo,
    store: &Store,
    selection: Range,
) -> Result<Target, MapError> {
    let (start, end) = file.mapper().range_offsets(selection)?;
    let pos = |offset: usize| Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
    let tree = file.tree();
    let look = Look {
        file,
        tree,
        info,
        start: pos(start),
        end: pos(end),
    };
    if let Some(path) = look.import() {
        return Ok(Target::Import(path));
    }
    if tree.file().name.is_some_and(|name| look.names(name)) {
        return Ok(Target::Package);
    }
    if let Some(unbuilt) = beside_syntax(file, selection, look.start, look.end) {
        return Ok(Target::Unbuilt(unbuilt));
    }
    let path = innermost(tree, file.src().len(), look.start, look.end);
    let jump = match path.last() {
        Some(&Node::Stmt(stmt)) => look.jump(&path, stmt),
        _ => None,
    };
    Ok(jump.unwrap_or_else(|| look.object(store, &path)))
}
