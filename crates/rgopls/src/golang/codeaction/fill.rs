//! Where the producer that fills a struct literal does not apply: what
//! gopls's `fillstruct.Diagnose` looks at, without what it decides
//! there.

use gosyntax::ast::{Expr, ExprId, Node, Tree};
use gotypes::{ObjId, Type, under};

use super::super::find::inspect;
use super::{Action, Ask, Typed, Unbuilt};

/// Whether `node` is a composite literal gopls might fill: of a
/// struct type, or a pointer to one, or of a type parameter, with only
/// keyed elements, and not one whose keys name each field it can fill
/// directly.
fn literal(tree: &Tree, typed: Typed<'_>, node: Node) -> bool {
    let Node::Expr(x) = node else {
        return false;
    };
    let Expr::CompositeLit(lit) = x.kind() else {
        return false;
    };
    let elts = tree.list(tree.get(lit).elts);
    let keyed = |elt: &ExprId| matches!(elt.kind(), Expr::KeyValue(_));
    if !elts.iter().all(keyed) {
        return false;
    }
    let store = typed.store;
    let Some(mut typ) = typed.info.type_of(x).map(|found| found.typ) else {
        return false;
    };
    if let Type::Pointer(elem) = store.types.get(typ) {
        typ = elem;
    }
    if let Type::TypeParam(_) = store.types.get(typ) {
        return true;
    }
    let Some(Type::Struct(strukt)) = under(store, typ).map(|typ| store.types.get(typ)) else {
        return false;
    };
    let fields = strukt.fields.of(&store.types.pools().objs);
    !filled(tree, typed, elts, fields)
}

/// Whether the keys `elts` of a struct literal each name a field of
/// `fields` itself, none through an embedded field, and are as many as
/// the fields the package can fill: gopls's literal that is already
/// populated or has no fillable fields.
fn filled(tree: &Tree, typed: Typed<'_>, elts: &[ExprId], fields: &[ObjId]) -> bool {
    let direct = |elt: &ExprId| {
        let Expr::KeyValue(pair) = elt.kind() else {
            return false;
        };
        let Expr::Ident(key) = tree.get(pair).key.kind() else {
            return false;
        };
        typed
            .info
            .use_of(key)
            .is_some_and(|field| fields.contains(&field))
    };
    if !elts.iter().all(direct) {
        return false;
    }
    let store = typed.store;
    let fillable = |field: &&ObjId| {
        store.objects.get(**field).is_some_and(|object| {
            object.pkg == Some(typed.pkg) || store.names.is_exported(object.name)
        })
    };
    let count = fields.iter().filter(fillable).count();
    count == 0 || count == elts.len()
}

/// Nothing, for a selection with no composite literal around it or
/// touching it.
///
/// # Errors
///
/// [`Unbuilt`] for one with such a literal.
pub(super) fn structs(ask: &Ask<'_>, typed: Typed<'_>) -> Result<Vec<Action>, Unbuilt> {
    let (start, end) = ask.span;
    let tree = ask.file.tree();
    let path = ask.path();
    let Some(&cursor) = path.last() else {
        return Ok(Vec::new());
    };
    let mut found = path.iter().any(|&node| literal(tree, typed, node));
    inspect(tree, cursor, |node| {
        found = found
            || (tree.pos(node) <= end && tree.end(node) >= start && literal(tree, typed, node));
        !found
    });
    if found {
        return Err(Unbuilt("the fields of struct literals"));
    }
    Ok(Vec::new())
}
