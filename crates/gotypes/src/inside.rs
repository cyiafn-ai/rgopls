//! The types that are written inside a type, for the walks that look
//! at each of them.

use crate::id::{ObjId, TypeId};
use crate::store::Store;
use crate::types::{Named, Type};

/// The type of an object.
pub fn typ_of(store: &Store, obj: ObjId) -> Option<TypeId> {
    store.objects.get(obj)?.typ
}

/// The type arguments of a defined type.
pub fn type_args<'s>(store: &'s Store, named: &Named) -> &'s [TypeId] {
    let instance = named.inst.and_then(|inst| store.instances.get(inst));
    instance.map_or(&[], |instance| {
        instance.targs.of(&store.types.pools().types)
    })
}

/// Whether nothing is inside `typ` that a walk or a substitution
/// looks at: a basic type, and a defined type that is neither generic
/// nor an instance. A substitution makes the invalid type of a generic
/// type without type arguments, so that is no leaf.
pub fn is_leaf(store: &Store, typ: TypeId) -> bool {
    let node = store.types.get(typ);
    if let Type::Named(at) = node {
        let named = store.types.named_at(at);
        return named.is_some_and(|named| named.tparams.is_empty() && named.inst.is_none());
    }
    matches!(node, Type::Basic(_))
}

/// Whether `any` says yes to a type inside `node`, asked in the order
/// they are written until one does: the element of an array, a slice,
/// a pointer or a channel, the key and the element of a map, the
/// fields of a struct, the parameters and results of a function type,
/// and the type arguments of a defined type. A field or a parameter
/// without a type is asked as none.
///
/// The other kinds have nothing inside that every walk looks at the
/// same way, and the answer for them is no.
pub fn any_inside<F: FnMut(Option<TypeId>) -> bool>(store: &Store, node: Type, mut any: F) -> bool {
    let types = &store.types;
    let mut vars = |vars: &[ObjId]| vars.iter().any(|&var| any(typ_of(store, var)));
    match node {
        Type::Array(array) => any(Some(array.elem)),
        Type::Slice(elem) | Type::Pointer(elem) => any(Some(elem)),
        Type::Chan(chan) => any(Some(chan.elem)),
        Type::Map(map) => any(Some(map.key)) || any(Some(map.elem)),
        Type::Struct(strukt) => vars(strukt.fields.of(&types.pools().objs)),
        Type::Signature(at) => {
            let signature = types.signature(at);
            vars(types.vars(signature.params)) || vars(types.vars(signature.results))
        }
        Type::Named(at) => {
            let targs = types
                .named_at(at)
                .map_or(&[][..], |named| type_args(store, named));
            targs.iter().any(|&targ| any(Some(targ)))
        }
        Type::Basic(_)
        | Type::Tuple(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Interface(_)
        | Type::Alias(_) => false,
    }
}
