//! The highlights of a name: every identifier of the file that means
//! the same object, as a read, a write or plain text. gopls's
//! `highlightIdentifier`.

use gosyntax::ast::{Decl, DeclId, Expr, ExprId, Id, Ident, Node, Spec, SpecId, Stmt, StmtId};
use gosyntax::token::Token;
use gotypes::{ObjId, ObjKind, Type, under};

use super::{Kind, Look};
use crate::golang::find::inspect;

/// The name that is highlighted.
struct Named<'a> {
    name: &'a [u8],
    object: Option<ObjId>,
}

/// Highlights the identifier `id` as `kind` when it is the name
/// `named` and means its object. Two names without an object are the
/// same, as in gopls.
fn same(look: &mut Look<'_>, named: &Named<'_>, id: Id<Ident>, kind: Kind) {
    let name = look.tree.get(id).name(look.src);
    if name == named.name && look.object_of(id) == named.object {
        look.node(Node::Expr(id.into()), kind);
    }
}

/// Highlights what is written when `x` is assigned to: the name, the
/// selected field, or what a `*` or parentheses hold.
fn written(look: &mut Look<'_>, named: &Named<'_>, mut x: ExprId) {
    loop {
        let kind = x.kind();
        if let Expr::Ident(id) = kind {
            return same(look, named, id, Kind::Write);
        }
        if let Expr::Selector(selector) = kind {
            return same(look, named, look.tree.get(selector).sel, Kind::Write);
        }
        if let Expr::Star(star) = kind {
            x = look.tree.get(star).x;
        } else if let Expr::Paren(paren) = kind {
            x = look.tree.get(paren).x;
        } else {
            return;
        }
    }
}

/// Whether the composite literal `x` is of a struct type or of a
/// pointer to one.
fn of_struct(look: &Look<'_>, x: ExprId) -> bool {
    let store = look.store;
    let typ = look.info.type_of(x).map(|found| found.typ);
    let below = |typ| under(store, typ).map(|typ| store.types.get(typ));
    let pointed = match typ.and_then(below) {
        Some(Type::Pointer(elem)) => below(elem),
        other => other,
    };
    matches!(pointed, Some(Type::Struct(_)))
}

/// Highlights every identifier of the file that is the name of `id`
/// and means its object: gopls's `highlightIdentifier`.
pub(super) fn uses(look: &mut Look<'_>, id: Id<Ident>) {
    let tree = look.tree;
    let named = Named {
        name: tree.get(id).name(look.src),
        object: look.object_of(id),
    };
    let mut nodes = Vec::new();
    inspect(tree, Node::File, |node| {
        nodes.push(node);
        true
    });
    for node in nodes {
        if let Node::Stmt(stmt) = node {
            uses_in_stmt(look, &named, stmt);
        } else if let Node::Decl(decl) = node {
            uses_in_decl(look, &named, decl);
        } else if let Node::Expr(x) = node {
            uses_in_expr(look, &named, x);
        } else if let Node::Field(field) = node {
            for &name in tree.list(tree.get(field).names) {
                same(look, &named, name, Kind::Text);
            }
        } else if let Node::Spec(spec) = node {
            uses_in_spec(look, &named, spec);
        }
    }
}

/// The part of [`uses`] for a specification: an import of the package
/// that is highlighted, at its name or else as a whole.
fn uses_in_spec(look: &mut Look<'_>, named: &Named<'_>, spec: SpecId) {
    let Spec::Import(import) = spec.kind() else {
        return;
    };
    if named.object.is_none() || look.info.import(import) != named.object {
        return;
    }
    match look.tree.get(import).name {
        Some(name) => look.node(Node::Expr(name.into()), Kind::Text),
        None => look.node(Node::Spec(spec), Kind::Text),
    }
}

/// The part of [`uses`] for a statement: what it assigns to, counts
/// up, sends to or ranges into is written.
fn uses_in_stmt(look: &mut Look<'_>, named: &Named<'_>, stmt: StmtId) {
    let tree = look.tree;
    let kind = stmt.kind();
    if let Stmt::Assign(assign) = kind {
        for &x in tree.list(tree.get(assign).lhs) {
            written(look, named, x);
        }
    } else if let Stmt::IncDec(stmt) = kind {
        written(look, named, tree.get(stmt).x);
    } else if let Stmt::Send(send) = kind {
        written(look, named, tree.get(send).chan);
    } else if let Stmt::Range(range) = kind {
        let range = tree.get(range);
        for x in [range.key, range.value].into_iter().flatten() {
            written(look, named, x);
        }
    }
}

/// The part of [`uses`] for a declaration: the names of constants and
/// variables are written.
fn uses_in_decl(look: &mut Look<'_>, named: &Named<'_>, decl: DeclId) {
    let tree = look.tree;
    let Decl::Gen(decl) = decl.kind() else {
        return;
    };
    let decl = tree.get(decl);
    if !matches!(decl.tok, Token::Const | Token::Var) {
        return;
    }
    for spec in tree.list(decl.specs) {
        let Spec::Value(spec) = spec.kind() else {
            continue;
        };
        for &name in tree.list(tree.get(spec).names) {
            same(look, named, name, Kind::Write);
        }
    }
}

/// The part of [`uses`] for an expression: the keys of a struct
/// literal are written, and a name is read when it is a variable and
/// plain text when it is anything else.
fn uses_in_expr(look: &mut Look<'_>, named: &Named<'_>, x: ExprId) {
    let tree = look.tree;
    let kind = x.kind();
    if let Expr::CompositeLit(lit) = kind
        && of_struct(look, x)
    {
        for elt in tree.list(tree.get(lit).elts) {
            if let Expr::KeyValue(pair) = elt.kind() {
                written(look, named, tree.get(pair).key);
            }
        }
    } else if let Expr::Ident(id) = kind {
        let object = look.object_of(id).and_then(|at| look.store.objects.get(at));
        let variable = object.is_some_and(|object| matches!(object.kind, ObjKind::Var { .. }));
        same(
            look,
            named,
            id,
            if variable { Kind::Read } else { Kind::Text },
        );
    }
}
