//! What the search for constraints asks of types: Go's
//! `AssignableTo` for a value of a type, and the terms of a type set
//! that x/tools' `typeparams.NormalTerms` gives.

use gotypes::{
    ChanDir, Store, Type, TypeId, has_name, identical, is_type_param, is_typed, specific_terms,
    type_set, unalias, under, unmet,
};

/// Whether a value of the type `v` can be assigned to a variable of
/// the type `t`: Go's `AssignableTo`. A value of an untyped type is
/// never asked about here: it has no methods, so no answer for it is
/// kept.
pub fn assignable(store: &Store, v: TypeId, t: TypeId) -> bool {
    let (v, t) = (unalias(store, v), unalias(store, t));
    if identical(store, v, t) {
        return true;
    }
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return false;
    };
    if !is_typed(store, vu) {
        return false;
    }
    let (vp, tp) = (is_type_param(store, v), is_type_param(store, t));
    let unnamed = !has_name(store, v) || !has_name(store, t);
    if identical(store, vu, tu) && unnamed && !vp && !tp {
        return true;
    }
    if is_interface(store, tu) && !tp {
        if implements(store, v, t) {
            return true;
        }
        if !vp {
            return false;
        }
    } else if is_interface_pointer(store, tu) && !vp {
        return false;
    }
    if is_interface(store, vu) && !vp && implements(store, t, v) {
        return false;
    }
    if let (Type::Chan(from), Type::Chan(to)) = (store.types.get(vu), store.types.get(tu))
        && from.dir == ChanDir::SendRecv
        && identical(store, from.elem, to.elem)
    {
        return unnamed;
    }
    if tp && !has_name(store, v) {
        return every_term(store, t, |term| assignable(store, v, term));
    }
    if vp && !has_name(store, t) {
        return every_term(store, v, |term| assignable(store, term, t));
    }
    false
}

/// Whether `v` implements the interface `t`, as the checker asks it.
fn implements(store: &Store, v: TypeId, t: TypeId) -> bool {
    unmet(store, v, t, false).is_none()
}

/// Whether the type `under` is an interface.
fn is_interface(store: &Store, under: TypeId) -> bool {
    matches!(store.types.get(under), Type::Interface(_))
}

/// Whether the type `under` is a pointer to an interface.
fn is_interface_pointer(store: &Store, under: TypeId) -> bool {
    let Type::Pointer(elem) = store.types.get(under) else {
        return false;
    };
    gotypes::under(store, elem).is_some_and(|elem| is_interface(store, elem))
}

/// Whether the type parameter `param` has specific types and `holds`
/// for each.
fn every_term(store: &Store, param: TypeId, holds: impl Fn(TypeId) -> bool) -> bool {
    let terms = specific_terms(store, param).unwrap_or_default();
    !terms.is_empty() && terms.iter().all(|term| holds(term.typ))
}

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
