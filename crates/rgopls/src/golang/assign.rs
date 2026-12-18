//! What Go's API says of two types without a checker:
//! `types.AssignableTo` and `types.ConvertibleTo`, which ask of a
//! value that is no constant.

use gotypes::{
    Basic, ChanDir, Info, Store, Type, TypeId, all_basic, has_name, has_nil, identical,
    is_type_param, is_typed, is_valid, max_type, specific_terms, type_set, unalias, under, unmet,
};

/// Whether a value of the untyped basic type `v` that is no constant
/// gets a type where the type `target` is wanted: Go's
/// `implicitTypeAndValue` without a checker.
fn implicit(store: &Store, v: TypeId, target: TypeId) -> bool {
    if !is_valid(store, target) {
        return true;
    }
    if !is_typed(store, target) {
        return max_type(store, v, target).is_some();
    }
    let Type::Basic(basic) = store.types.get(v) else {
        return false;
    };
    let nil = basic == Basic::UntypedNil;
    let Some(u) = under(store, target) else {
        return false;
    };
    let found = store.types.get(u);
    if matches!(found, Type::Basic(_)) {
        return untyped_fits(store, target, basic);
    }
    if matches!(found, Type::Interface(_)) {
        if is_type_param(store, target) {
            return every_term(store, target, |term| {
                under(store, term).is_some_and(|u| implicit(store, v, u))
            });
        }
        return nil || type_set(store, u).is_some_and(gotypes::TypeSet::is_all);
    }
    nil && matches!(
        found,
        Type::Pointer(_) | Type::Signature(_) | Type::Slice(_) | Type::Map(_) | Type::Chan(_)
    )
}

/// Whether an untyped constant of the kind `basic` fits the basic type
/// under `target`.
fn untyped_fits(store: &Store, target: TypeId, basic: Basic) -> bool {
    if basic == Basic::UntypedBool {
        all_basic(store, target, Info::BOOLEAN)
    } else if matches!(
        basic,
        Basic::UntypedInt | Basic::UntypedRune | Basic::UntypedFloat | Basic::UntypedComplex
    ) {
        all_basic(store, target, Info::NUMERIC)
    } else if basic == Basic::UntypedString {
        all_basic(store, target, Info::STRING)
    } else {
        basic == Basic::UntypedNil && has_nil(store, target)
    }
}

/// Whether a value of the type `v` converts to the type `t`: Go's
/// `ConvertibleTo`.
pub fn convertible(store: &Store, v: TypeId, t: TypeId) -> bool {
    if assignable(store, v, t) {
        return true;
    }
    let (v, t) = (unalias(store, v), unalias(store, t));
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return false;
    };
    if gocheck::converts(store, (v, t), (vu, tu)) {
        return true;
    }
    if let Type::Slice(elem) = store.types.get(vu) {
        let target = store.types.get(tu);
        let array = if let Type::Array(array) = target {
            Some(array)
        } else if let Type::Pointer(to) = target
            && let Some(Type::Array(array)) = under(store, to).map(|to| store.types.get(to))
        {
            Some(array)
        } else {
            None
        };
        if array.is_some_and(|array| identical(store, elem, array.elem)) {
            return true;
        }
    }
    let (vp, tp) = (is_type_param(store, v), is_type_param(store, t));
    match (vp, tp) {
        (true, true) => every_term(store, v, |from| {
            every_term(store, t, |to| convertible(store, from, to))
        }),
        (true, false) => every_term(store, v, |from| convertible(store, from, t)),
        (false, true) => every_term(store, t, |to| convertible(store, v, to)),
        (false, false) => false,
    }
}

/// Whether a value of the type `v` can be assigned to a variable of
/// the type `t`: Go's `AssignableTo`, which asks of a value that is no
/// constant.
pub fn assignable(store: &Store, v: TypeId, t: TypeId) -> bool {
    let (v, t) = (unalias(store, v), unalias(store, t));
    if !is_valid(store, t) || identical(store, v, t) {
        return true;
    }
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return false;
    };
    let (vp, tp) = (is_type_param(store, v), is_type_param(store, t));
    if !is_typed(store, vu) {
        return if tp {
            every_term(store, t, |term| implicit(store, vu, term))
        } else {
            implicit(store, vu, t)
        };
    }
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
pub fn is_interface(store: &Store, under: TypeId) -> bool {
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
