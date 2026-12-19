//! The elements of composite literals, each assigned to its field,
//! key or element type: x/tools' case of a `CompositeLit`.

use gosyntax::ast::{CompositeLit, Expr, ExprId};
use gotypes::{ObjId, Type, TypeId};

use super::Finder;
use super::types::terms;
use crate::golang::objects::deref;

/// The elements of a composite literal of the type `typ`.
pub(super) fn composite(f: &mut Finder<'_, '_>, typ: TypeId, lit: CompositeLit) {
    let elts = f.tree.list(lit.elts);
    for term in terms(f.store, deref(f.store, typ)) {
        let Some(under) = gotypes::under(f.store, term) else {
            continue;
        };
        literal(f, under, elts);
    }
}

/// The elements of a composite literal whose type has a term
/// with the underlying type `under`.
fn literal(f: &mut Finder<'_, '_>, under: TypeId, elts: &[ExprId]) {
    match f.store.types.get(under) {
        Type::Struct(fields) => {
            let fields = fields.fields.of(&f.store.types.pools().objs);
            for (i, &elt) in elts.iter().enumerate() {
                field_value(f, elt, fields.get(i).copied());
            }
        }
        Type::Map(map) => entries(f, (map.key, map.elem), elts),
        Type::Array(array) => elements(f, array.elem, elts),
        Type::Slice(elem) => elements(f, elem, elts),
        Type::Basic(_)
        | Type::Pointer(_)
        | Type::Chan(_)
        | Type::Tuple(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Signature(_)
        | Type::Interface(_)
        | Type::Named(_)
        | Type::Alias(_) => {
            for &elt in elts {
                f.expr(elt);
            }
        }
    }
}

/// The entries of a map literal whose map has the key and element
/// types `types`.
fn entries(f: &mut Finder<'_, '_>, types: (TypeId, TypeId), elts: &[ExprId]) {
    for &elt in elts {
        let Expr::KeyValue(kv) = elt.kind() else {
            continue;
        };
        let kv = f.tree.get(kv);
        let key = f.expr(kv.key);
        f.assign(types.0, key);
        let value = f.expr(kv.value);
        f.assign(types.1, value);
    }
}

/// An element of a struct literal: a value with its field's name,
/// or the value of the field `field` at its place.
fn field_value(f: &mut Finder<'_, '_>, elt: ExprId, field: Option<ObjId>) {
    if let Expr::KeyValue(kv) = elt.kind() {
        let kv = f.tree.get(kv);
        let key = kv.key.kind();
        let named = if let Expr::Ident(id) = key {
            f.info.use_of(id)
        } else {
            None
        };
        let typ = named.and_then(|obj| f.store.objects.get(obj)?.typ);
        let value = f.expr(kv.value);
        if let Some(typ) = typ {
            f.assign(typ, value);
        }
        return;
    }
    let value = f.expr(elt);
    if let Some(typ) = field.and_then(|field| f.store.objects.get(field)?.typ) {
        f.assign(typ, value);
    }
}

/// The elements of an array or slice literal, keys left out.
fn elements(f: &mut Finder<'_, '_>, elem: TypeId, elts: &[ExprId]) {
    for &elt in elts {
        let value = if let Expr::KeyValue(kv) = elt.kind() {
            f.tree.get(kv).value
        } else {
            elt
        };
        let typ = f.expr(value);
        f.assign(elem, typ);
    }
}
