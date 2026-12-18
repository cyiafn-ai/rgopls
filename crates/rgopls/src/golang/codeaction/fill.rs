//! The producer that fills a struct literal: gopls's
//! `refactorRewriteFillStruct` with x/tools' `fillstruct.Diagnose`,
//! which offers "Fill T" for each literal at the selection that lacks
//! fields. The edits come later, from the fixer in `filled`.

use std::collections::HashSet;

use gosyntax::ast::{Expr, ExprId, Id, Ident, Node, Tree};
use gotypes::{
    ObjId, PkgId, Qualifier, Selection, Store, Type, TypeId, is_type_param, lookup_selection,
    type_string, under,
};

use super::super::File;
use super::super::find::inspect;
use super::super::objects::type_of;
use super::{Action, Argument, Ask, Command, How, Typed, Unbuilt};

/// The Go version from which a key of a struct literal may name a
/// field of an embedded field.
const PROMOTED: &str = "go1.27";

/// Whether a file of the Go version `version` may name promoted fields
/// in a struct literal: gopls's `supportsEmbedFields`.
pub(super) fn promotes(version: &str) -> bool {
    !version.is_empty() && gover::version::compare(&gover::version::lang(version), PROMOTED).is_ge()
}

/// The type of a literal of type `typ` without the pointer that an
/// elided `&T` literal has: x/tools' `typeparams.Deref`.
///
/// # Errors
///
/// [`Unbuilt`] for a type parameter, whose core type is not built here.
pub(super) fn deref(store: &Store, typ: TypeId) -> Result<TypeId, Unbuilt> {
    if is_type_param(store, typ) {
        return Err(Unbuilt("literals of a type parameter"));
    }
    match under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Pointer(elem)) => Ok(elem),
        _ => Ok(typ),
    }
}

/// The struct type under `typ`, if there is one.
pub(super) fn struct_of(store: &Store, typ: TypeId) -> Option<gotypes::Struct> {
    match under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Struct(strukt)) => Some(strukt),
        _ => None,
    }
}

/// The fields of `strukt`.
pub(super) fn fields_of(store: &Store, strukt: gotypes::Struct) -> &[ObjId] {
    strukt.fields.of(&store.types.pools().objs)
}

/// Whether the package `pkg` can fill the field `field`: it is of the
/// package or exported.
pub(super) fn fillable(store: &Store, pkg: PkgId, field: ObjId) -> bool {
    store
        .objects
        .get(field)
        .is_some_and(|object| object.pkg == Some(pkg) || store.names.is_exported(object.name))
}

/// The embedded fields that the selection `seln` goes through, with
/// the struct type of each: x/tools' `ImplicitFieldSelections`.
pub(super) fn implicit(store: &Store, seln: &Selection) -> Vec<(ObjId, gotypes::Struct)> {
    let mut found = Vec::new();
    let mut typ = seln.recv;
    let index = seln.index.as_slice();
    for &at in index
        .get(..index.len().saturating_sub(1))
        .unwrap_or_default()
    {
        if let Some(Type::Pointer(elem)) = under(store, typ).map(|under| store.types.get(under)) {
            typ = elem;
        }
        let Some(strukt) = struct_of(store, typ) else {
            break;
        };
        let at = usize::try_from(at).unwrap_or(usize::MAX);
        let Some(&field) = fields_of(store, strukt).get(at) else {
            break;
        };
        let Some(field_type) = store.objects.get(field).and_then(|object| object.typ) else {
            break;
        };
        let inner = deref_struct(store, field_type);
        let Some(inner) = inner else {
            break;
        };
        found.push((field, inner));
        typ = field_type;
    }
    found
}

/// The struct type under `typ` or under the pointer `typ` is.
fn deref_struct(store: &Store, typ: TypeId) -> Option<gotypes::Struct> {
    let typ = match under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Pointer(elem)) => elem,
        _ => typ,
    };
    struct_of(store, typ)
}

/// An element of a literal without a key.
pub(super) struct Unkeyed;

/// The key of the element `elt` of a literal, none for a key that is
/// no identifier.
///
/// # Errors
///
/// [`Unkeyed`] for an element without a key.
pub(super) fn key_name(tree: &Tree, elt: ExprId) -> Result<Option<Id<Ident>>, Unkeyed> {
    let Expr::KeyValue(pair) = elt.kind() else {
        return Err(Unkeyed);
    };
    let Expr::Ident(key) = tree.get(pair).key.kind() else {
        return Ok(None);
    };
    Ok(Some(key))
}

/// "Fill T" for each struct literal at the selection that lacks
/// fields, the literals around the selection first, innermost first,
/// then those inside it.
///
/// # Errors
///
/// [`Unbuilt`] for a literal of a type parameter, or one that cannot
/// be placed.
pub(super) fn structs(ask: &Ask<'_>, typed: Typed<'_>) -> Result<Vec<Action>, Unbuilt> {
    let (start, end) = ask.span;
    let file = ask.file;
    let tree = file.tree();
    let path = ask.path();
    let Some(&cursor) = path.last() else {
        return Ok(Vec::new());
    };
    let mut lits: Vec<Node> = path
        .iter()
        .rev()
        .copied()
        .filter(|&node| literal(node).is_some())
        .collect();
    inspect(tree, cursor, |node| {
        let touches = tree.pos(node) <= end && tree.end(node) >= start;
        if node != cursor && touches && literal(node).is_some() {
            lits.push(node);
        }
        true
    });
    let promoted = promotes(typed.info.version());
    let mut actions = Vec::new();
    for node in lits {
        let Some(lit) = literal(node) else {
            continue;
        };
        let Some(name) = lacking(file, typed, lit, promoted)? else {
            continue;
        };
        let range = file.range(tree.pos(node), tree.end(node));
        let range = range.ok_or(Unbuilt("a literal past the end of the file"))?;
        let title = format!("Fill {name}");
        actions.push(Action {
            title: title.clone(),
            kind: "refactor.rewrite.fillStruct",
            how: How::Resolvable(Command {
                title,
                name: "gopls.apply_fix",
                arguments: vec![Argument::Fix("fillstruct", Some(range))],
            }),
        });
    }
    Ok(actions)
}

/// The composite literal `node` is, if it is one.
pub(super) const fn literal(node: Node) -> Option<ExprId> {
    let Node::Expr(x) = node else {
        return None;
    };
    if let Expr::CompositeLit(_) = x.kind() {
        Some(x)
    } else {
        None
    }
}

/// The name gopls gives the type of the struct literal `lit` where the
/// literal lacks fields it can fill.
fn lacking(
    file: &File,
    typed: Typed<'_>,
    lit: ExprId,
    promoted: bool,
) -> Result<Option<String>, Unbuilt> {
    let store = typed.store;
    let tree = file.tree();
    let Some(typ) = type_of(typed.info, store, lit) else {
        return Ok(None);
    };
    let typ = deref(store, typ)?;
    let Some(strukt) = struct_of(store, typ) else {
        return Ok(None);
    };
    let count = |strukt| {
        let fields = fields_of(store, strukt);
        fields
            .iter()
            .filter(|&&field| fillable(store, typed.pkg, field))
            .count()
    };
    let mut wanted = i64::try_from(count(strukt)).unwrap_or(i64::MAX);
    let mut expanded = HashSet::new();
    let Expr::CompositeLit(at) = lit.kind() else {
        return Ok(None);
    };
    let elts = tree.list(tree.get(at).elts);
    for &elt in elts {
        let Ok(key) = key_name(tree, elt) else {
            return Ok(None);
        };
        let Some(key) = key else {
            continue;
        };
        let name = tree.get(key).name(file.src());
        let name = String::from_utf8_lossy(name);
        let Some(seln) = lookup_selection(store, typ, true, (Some(typed.pkg), &name)) else {
            continue;
        };
        let length = seln.index.as_slice().len();
        if length > 1 && !promoted {
            continue;
        }
        let through = implicit(store, &seln);
        if through.len() + 1 < length {
            continue;
        }
        for (field, inner) in through {
            if expanded.insert(field) {
                wanted += i64::try_from(count(inner)).unwrap_or(i64::MAX) - 1;
            }
        }
    }
    let given = i64::try_from(elts.len()).unwrap_or(i64::MAX);
    if wanted == 0 || wanted == given {
        return Ok(None);
    }
    Ok(Some(title_name(store, typed.pkg, typ, strukt)))
}

/// The name of the literal type `typ` in a title: its text, or a
/// sketch of the fields of an anonymous struct.
fn title_name(store: &Store, pkg: PkgId, typ: TypeId, strukt: gotypes::Struct) -> String {
    if !matches!(store.types.get(typ), Type::Struct(_)) {
        return type_string(store, Some(typ), Qualifier::Called(pkg));
    }
    let mut name = String::from("anonymous struct{ ");
    for &field in fields_of(store, strukt) {
        if !fillable(store, pkg, field) {
            continue;
        }
        if name.len() > 38 {
            name.push_str("...");
            break;
        }
        let Some(object) = store.objects.get(field) else {
            continue;
        };
        name.push_str(store.names.get(object.name));
        name.push_str(": ");
        name.push_str(&type_string(store, object.typ, Qualifier::Path));
        name.push_str("; ");
    }
    name.push_str(" }");
    name
}
