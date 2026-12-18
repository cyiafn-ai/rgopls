//! The syntax that declares an object and the doc comment gopls picks
//! for it: gopls's `findDeclInfo` and `chooseDocComment`.

use gosyntax::ast::{
    CommentGroup, Decl, DeclId, Field, Id, Node, Spec, SpecId, Stmt, StmtId, Tree,
};

use super::super::find::innermost;
use super::File;

/// The innermost declaration, spec, field and assignment around the
/// name that declares an object, as gopls's `findDeclInfo` finds them.
#[derive(Clone, Copy, Debug, Default)]
struct DeclInfo {
    decl: Option<DeclId>,
    spec: Option<SpecId>,
    field: Option<Id<Field>>,
    assign: Option<StmtId>,
}

/// What a declaring name is to the node `parent` above it, as far as
/// gopls's `findDeclInfo` asks.
enum Edge {
    /// The name of a function declaration.
    FuncName,
    /// A name or the path of a spec.
    SpecName,
    /// A name on the left of an assignment.
    Assigned,
    /// A name of a field, or the type of a field without names.
    OfField(Id<Field>),
    /// Anything else.
    Other,
}

/// What `child` is to `parent` in `tree`.
fn edge(tree: &Tree, parent: Node, child: Node) -> Edge {
    let is = |id: Node| id == child;
    if let Node::Decl(decl) = parent
        && let Decl::Func(func) = decl.kind()
        && is(tree.get(func).name.into())
    {
        return Edge::FuncName;
    }
    if let Node::Spec(spec) = parent {
        let named = match spec.kind() {
            Spec::Import(import) => {
                let import = tree.get(import);
                import.name.is_some_and(|name| is(name.into())) || is(import.path.into())
            }
            Spec::Value(value) => tree
                .list(tree.get(value).names)
                .iter()
                .any(|&n| is(n.into())),
            Spec::Type(ty) => is(tree.get(ty).name.into()),
        };
        if named {
            return Edge::SpecName;
        }
    }
    if let Node::Stmt(stmt) = parent
        && let Stmt::Assign(assign) = stmt.kind()
        && tree
            .list(tree.get(assign).lhs)
            .iter()
            .any(|&x| is(x.into()))
    {
        return Edge::Assigned;
    }
    if let Node::Field(id) = parent {
        let field = tree.get(id);
        let named = tree.list(field.names).iter().any(|&n| is(n.into()));
        let typed = field.names.is_empty() && is(field.ty.into());
        if named || typed {
            return Edge::OfField(id);
        }
    }
    Edge::Other
}

/// gopls's `findDeclInfo` on the nodes `path` from the file down to
/// the declaring name.
fn decl_info(tree: &Tree, path: &[Node]) -> DeclInfo {
    let mut field = None;
    for (at, pair) in path.windows(2).enumerate().rev() {
        let &[parent, child] = pair else {
            continue;
        };
        let above = || at.checked_sub(1).and_then(|up| path.get(up)).copied();
        match edge(tree, parent, child) {
            Edge::FuncName => {
                let Node::Decl(decl) = parent else { continue };
                return DeclInfo {
                    decl: Some(decl),
                    ..DeclInfo::default()
                };
            }
            Edge::SpecName => {
                let (Node::Spec(spec), Some(Node::Decl(decl))) = (parent, above()) else {
                    continue;
                };
                return DeclInfo {
                    decl: Some(decl),
                    spec: Some(spec),
                    ..DeclInfo::default()
                };
            }
            Edge::Assigned => {
                let Node::Stmt(assign) = parent else { continue };
                return DeclInfo {
                    assign: Some(assign),
                    ..DeclInfo::default()
                };
            }
            Edge::OfField(id) => {
                field = Some(id);
                break;
            }
            Edge::Other => {}
        }
    }
    let Some(field) = field else {
        return DeclInfo::default();
    };
    // From the node above the name up: the outermost type spec before
    // the declaration.
    let mut spec = None;
    for &node in path.iter().rev().skip(1) {
        if let Node::Spec(id) = node
            && matches!(id.kind(), Spec::Type(_))
        {
            spec = Some(id);
        }
        if let Node::Decl(decl) = node
            && matches!(decl.kind(), Decl::Func(_) | Decl::Gen(_))
        {
            return DeclInfo {
                decl: Some(decl),
                spec,
                field: Some(field),
                assign: None,
            };
        }
    }
    DeclInfo::default()
}

/// The comment group that ends on the line above the assignment
/// `assign` and starts at the start of its line: what gopls takes as
/// the doc comment of a name an assignment declares.
fn above(file: &File, assign: StmtId) -> Option<Id<CommentGroup>> {
    let tree = file.tree();
    let line = file.line(tree.pos(Node::Stmt(assign)));
    let ends = |id: Id<CommentGroup>| file.line(tree.end(Node::CommentGroup(id)));
    let ids: Vec<Id<CommentGroup>> = tree.ids::<CommentGroup>().collect();
    let first = ids.partition_point(|&id| ends(id) < line.saturating_sub(1));
    let &found = ids.get(first)?;
    if ends(found) != line.saturating_sub(1) {
        return None;
    }
    let start = tree.pos(Node::CommentGroup(found));
    let line_start = file.line_start(file.line(start))?;
    (start.offset().saturating_sub(line_start.offset()) <= 1).then_some(found)
}

/// gopls's `chooseDocComment` for the declaration info `info`.
fn choose(file: &File, info: DeclInfo) -> Option<Id<CommentGroup>> {
    let tree = file.tree();
    if let Some(assign) = info.assign
        && let Stmt::Assign(id) = assign.kind()
        && tree.get(id).lhs.len() == 1
        && let Some(found) = above(file, assign)
    {
        return Some(found);
    }
    if let Some(field) = info.field {
        let field = tree.get(field);
        return field.doc.or(field.comment);
    }
    match info.decl?.kind() {
        Decl::Func(func) => tree.get(func).doc,
        Decl::Gen(gen_decl) => {
            let doc = tree.get(gen_decl).doc;
            match info.spec?.kind() {
                Spec::Value(value) => {
                    let value = tree.get(value);
                    value.doc.or(doc).or(value.comment)
                }
                Spec::Type(ty) => {
                    let ty = tree.get(ty);
                    ty.doc.or(doc).or(ty.comment)
                }
                Spec::Import(_) => None,
            }
        }
        Decl::Bad(_) => None,
    }
}

/// What gopls reads of the declaration of an object.
#[derive(Clone, Copy, Debug)]
pub struct Declared {
    /// The doc comment it shows.
    pub doc: Option<Id<CommentGroup>>,
    /// The field that declares the object, for a field or a parameter.
    pub field: Option<Id<Field>>,
    /// The specification around the name.
    pub spec: Option<SpecId>,
}

/// What gopls reads of the declaration of the object whose name in
/// `file` starts at `pos`.
#[must_use]
pub fn declared(file: &File, pos: gosyntax::ast::Pos) -> Declared {
    let path = innermost(file.tree(), file.src().len(), pos, pos);
    let info = decl_info(file.tree(), &path);
    Declared {
        doc: choose(file, info),
        field: info.field,
        spec: info.spec,
    }
}
