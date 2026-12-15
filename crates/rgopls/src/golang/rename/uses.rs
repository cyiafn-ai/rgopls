//! Where a renaming finds the identifiers and scopes of a package:
//! the uses of an object, those of them that are no selections,
//! where an identifier is in the store, the
//! scope around it.

use gocheck::FileInfo;
use gosyntax::ast::{Decl, Expr, ExprId, Id, Ident, Node, Pos, SelectorExpr, Spec, Tree};
use gotypes::{ObjId, ScopeId};

use super::Package;
use super::doc::path_to;

/// An identifier of a package: the index of its file and its node.
pub type Use = (usize, Id<Ident>);

/// The identifiers of the package that use `obj`, in the order of
/// the files and their texts.
pub fn uses(package: &Package<'_>, obj: ObjId) -> Vec<Use> {
    let mut found = Vec::new();
    for (at, unit) in package.units.iter().enumerate() {
        let tree = unit.file.tree();
        let mut here: Vec<Id<Ident>> = tree
            .ids::<Ident>()
            .filter(|&id| unit.info.use_of(id) == Some(obj))
            .collect();
        here.sort_by_key(|&id| tree.get(id).pos);
        found.extend(here.into_iter().map(|id| (at, id)));
    }
    found
}

/// The uses of `obj` that name it on their own, not after a `.` of
/// a selector: gopls's `forEachLexicalRef`. In another package that
/// are only the uses through an import with a dot.
pub fn lexical(package: &Package<'_>, obj: ObjId) -> Vec<Use> {
    let mut found = uses(package, obj);
    found.retain(|&(unit, id)| {
        package.units.get(unit).is_some_and(|unit| {
            let tree = unit.file.tree();
            !tree.ids::<SelectorExpr>().any(|x| tree.get(x).sel == id)
        })
    });
    found
}

/// Where the identifier `id` of the file at `unit` is in the store.
pub fn ident_pos(package: &Package<'_>, unit: usize, id: Id<Ident>) -> Pos {
    let pos = package
        .units
        .get(unit)
        .map_or(Pos::NONE, |file| file.file.tree().get(id).pos);
    package.lift(unit, pos)
}

/// The innermost scope around the identifier `id` of the file at
/// `unit`: x/tools' `EnclosingScope`.
pub fn enclosing_scope(package: &Package<'_>, unit: usize, id: Id<Ident>) -> Option<ScopeId> {
    let unit = package.units.get(unit)?;
    let (tree, info) = (unit.file.tree(), unit.info);
    let path = path_to(unit.file, id);
    path.iter().rev().find_map(|&node| match node {
        Node::Decl(decl) => match decl.kind() {
            Decl::Func(func) => info.func_scope(tree.get(func).ty),
            Decl::Gen(_) | Decl::Bad(_) => None,
        },
        Node::Expr(x) => func_scope(tree, info, x),
        Node::Stmt(stmt) => info.stmt_scope(stmt),
        Node::Spec(spec) => match spec.kind() {
            Spec::Type(spec) => info.spec_scope(spec),
            Spec::Import(_) | Spec::Value(_) => None,
        },
        Node::File => info.scope(),
        Node::Field(_) | Node::FieldList(_) | Node::Comment(_) | Node::CommentGroup(_) => None,
    })
}

/// The scope of the function literal or type `x`, if it is one.
fn func_scope(tree: &Tree, info: &FileInfo, x: ExprId) -> Option<ScopeId> {
    if let Expr::FuncLit(lit) = x.kind() {
        return info.func_scope(tree.get(lit).ty);
    }
    if let Expr::FuncType(func) = x.kind() {
        return info.func_scope(func);
    }
    None
}
