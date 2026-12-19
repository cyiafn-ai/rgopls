//! The hints of composite literals: gopls's `compositeLiteralTypes`
//! and `compositeLiteralFields`.

use gosyntax::ast::{CompositeLit, Expr, ExprId, Id};
use gotypes::{ObjId, Type, TypeId, lookup_selection, under};

use super::{Hint, Shows, Walk, Which};
use crate::golang::objects::{deref, unpointer};

/// gopls's `compositeLiteralTypes` for the literal `x`: its type,
/// where the source leaves it out.
pub(super) fn literal_type(walk: &mut Walk<'_>, x: ExprId, lit: Id<CompositeLit>) {
    let Some(mut typ) = walk.type_of(x) else {
        return;
    };
    let lit = walk.tree().get(lit);
    if lit.ty.is_some() {
        return;
    }
    let store = walk.typed.store;
    let prefix = if let Some(Type::Pointer(elem)) = walk.core(typ).map(|core| store.types.get(core))
    {
        typ = elem;
        "&"
    } else {
        ""
    };
    let Some(start) = walk.position(lit.lbrace) else {
        return;
    };
    let label = format!("{prefix}{}", walk.type_text(typ));
    walk.add(
        Which::CompositeLiteralTypes,
        Hint::new(start, &label, Shows::Type, (false, false)),
    );
}

/// gopls's `compositeLiteralFields` for the struct literal `x`: the
/// field of each value without a key, and the embedded fields on
/// the way to each key. Each hint has the edits of them all.
pub(super) fn literal_fields(walk: &mut Walk<'_>, x: ExprId, lit: Id<CompositeLit>) {
    let Some(typ) = walk.type_of(x) else {
        return;
    };
    let store = walk.typed.store;
    let typ = unpointer(store, typ);
    let Some(strct) = walk.core(typ) else {
        return;
    };
    let Type::Struct(fields) = store.types.get(strct) else {
        return;
    };
    let fields = fields.fields.of(&store.types.pools().objs);
    let mut hints: Vec<Hint> = Vec::new();
    let mut edits = Vec::new();
    for (at, &elt) in walk
        .tree()
        .list(walk.tree().get(lit).elts)
        .iter()
        .enumerate()
    {
        let (label, pad) = if let Expr::KeyValue(pair) = elt.kind() {
            (
                implicit_fields(walk, strct, walk.tree().get(pair).key),
                false,
            )
        } else {
            let name = fields
                .get(at)
                .map_or_else(String::new, |&field| format!("{}:", name_of(walk, field)));
            (name, true)
        };
        if label.is_empty() {
            continue;
        }
        let Some(start) = walk.position(walk.tree().pos(elt)) else {
            continue;
        };
        hints.push(Hint::new(start, &label, Shows::Parameter, (false, pad)));
        let here = protocol::Range { start, end: start };
        edits.push((here, label));
    }
    for mut hint in hints {
        hint.edits.clone_from(&edits);
        walk.add(Which::CompositeLiteralFields, hint);
    }
}

/// The names of the embedded fields on the way from the struct
/// `strct` to the field that `key` names, each with a dot after it.
fn implicit_fields(walk: &Walk<'_>, strct: TypeId, key: ExprId) -> String {
    let Expr::Ident(id) = key.kind() else {
        return String::new();
    };
    let store = walk.typed.store;
    let pkg = walk
        .typed
        .info
        .use_of(id)
        .and_then(|obj| store.objects.get(obj)?.pkg);
    let name = walk.tree().get(id).name(walk.file.src());
    let name = String::from_utf8_lossy(name);
    let Some(selection) = lookup_selection(store, strct, true, (pkg, &name)) else {
        return String::new();
    };
    let mut label = String::new();
    let mut typ = strct;
    let index = selection.index.as_slice();
    for &at in index
        .get(..index.len().saturating_sub(1))
        .unwrap_or_default()
    {
        let typ_now = deref(store, typ);
        let Some(Type::Struct(fields)) = under(store, typ_now).map(|u| store.types.get(u)) else {
            break;
        };
        let fields = fields.fields.of(&store.types.pools().objs);
        let Some(&field) = usize::try_from(at).ok().and_then(|at| fields.get(at)) else {
            break;
        };
        label.push_str(name_of(walk, field));
        label.push('.');
        let Some(next) = store.objects.get(field).and_then(|field| field.typ) else {
            break;
        };
        typ = next;
    }
    label
}

/// The name of the object `obj`.
fn name_of<'a>(walk: &Walk<'a>, obj: ObjId) -> &'a str {
    let store = walk.typed.store;
    store
        .objects
        .get(obj)
        .map_or("", |object| store.names.get(object.name))
}
