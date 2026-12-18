//! What the search for constraints asks of types: the terms of a type
//! set that x/tools' `typeparams.NormalTerms` gives.

use gotypes::{Store, Type, TypeId, is_type_param, specific_terms, type_set, unalias, under};

use crate::golang::assign::is_interface;

/// The types of the terms of the type set of `typ`, as x/tools'
/// `typeparams.NormalTerms`: those of a type parameter's constraint or
/// of an interface, and for any other type the type itself. A set
/// of every type has none.
pub fn terms(store: &Store, typ: TypeId) -> Vec<TypeId> {
    let plain = unalias(store, typ);
    if is_type_param(store, plain) {
        let terms = specific_terms(store, plain).unwrap_or_default();
        return terms.iter().map(|term| term.typ).collect();
    }
    let interface = under(store, plain).filter(|&under| is_interface(store, under));
    match interface {
        Some(_) => type_set(store, plain).map_or_else(Vec::new, |set| {
            set.terms.terms().iter().map(|term| term.at.typ).collect()
        }),
        None => vec![typ],
    }
}

/// What is under the first term of the type set of `typ` whose
/// underlying type `fits`: x/tools' `hasUnderlyingTermOf`.
pub fn under_term<F: Fn(&Type) -> bool>(store: &Store, typ: TypeId, fits: F) -> Option<TypeId> {
    terms(store, typ)
        .into_iter()
        .filter_map(|term| under(store, term))
        .find(|&under| fits(&store.types.get(under)))
}

/// The types of the variables of the tuple `tuple`, and none for a
/// type that is no tuple.
pub fn tuple_types(store: &Store, tuple: Option<TypeId>) -> Vec<TypeId> {
    let Some(Type::Tuple(vars)) = tuple.map(|tuple| store.types.get(tuple)) else {
        return Vec::new();
    };
    let vars = vars.of(&store.types.pools().objs);
    vars.iter()
        .filter_map(|&var| store.objects.get(var)?.typ)
        .collect()
}

/// The element type of `typ` if it is a pointer, and else `typ`:
/// x/tools' `typeparams.Deref`.
pub fn deref(store: &Store, typ: TypeId) -> TypeId {
    match under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Pointer(elem)) => elem,
        _ => typ,
    }
}
