//! The receivers of the other methods of a type, renamed with the one
//! declared at a selection: gopls's `renameReceivers`.

use gosyntax::ast::{Id, Ident};
use gotypes::{ObjId, ObjKind, Type, VarKind};

use super::super::objects::recv_base;

use super::doc::path_to;
use super::{Edit, Package, Renamer, enclosing_func};

/// The edits that rename to `to` the receivers of the other methods.
///
/// Those are the methods of the type whose method declares the
/// receiver `obj` at the identifier `id` of the file at `unit`.
/// Nothing where `id` is no declaration of a receiver; a receiver
/// that cannot be renamed is left as it is.
#[must_use]
pub fn receivers(
    package: &Package<'_>,
    unit: usize,
    id: Id<Ident>,
    obj: ObjId,
    to: &str,
) -> Vec<Edit> {
    let store = package.store;
    let Some((at, object)) = package.units.get(unit).zip(store.objects.get(obj)) else {
        return Vec::new();
    };
    let declares = package.lift(unit, at.file.tree().get(id).pos) == object.pos;
    if !declares
        || !matches!(
            object.kind,
            ObjKind::Var {
                kind: VarKind::Recv,
                ..
            }
        )
    {
        return Vec::new();
    }
    let path = path_to(at.file, id);
    let tree = at.file.tree();
    let decl = enclosing_func(&path);
    let method = decl.and_then(|decl| at.info.def(tree.get(decl).name)?.object());
    let Some(method) = method else {
        return Vec::new();
    };
    let mut edits = Vec::new();
    for other in methods_beside(package, method) {
        let recv = store.objects.get(other).and_then(|other| {
            let Type::Signature(sig) = store.types.get(other.typ?) else {
                return None;
            };
            store.types.signature(sig).recv
        });
        let Some((recv, name)) = recv.and_then(|recv| Some((recv, store.objects.get(recv)?.name)))
        else {
            continue;
        };
        let mut renamer = Renamer::new(*package, store.names.get(name), to);
        if renamer.check_all(&[recv])
            && let Ok(found) = renamer.edits()
        {
            edits.extend(found);
        }
    }
    edits
}

/// The methods of the type that the receiver of `method` names, but
/// `method`: gopls's `RecvBase` and the methods of its origin.
fn methods_beside(package: &Package<'_>, method: ObjId) -> Vec<ObjId> {
    let store = package.store;
    let named = recv_base(store, method).and_then(|(_, at)| store.types.named_at(at));
    let Some(named) = named else {
        return Vec::new();
    };
    let methods = named.methods.of(&store.types.pools().objs);
    methods
        .iter()
        .copied()
        .filter(|&other| other != method)
        .collect()
}
