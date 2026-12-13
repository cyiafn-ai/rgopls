//! What kind of type a type is: Go's `predicates.go` without `Identical`.

use std::borrow::Cow;

use crate::basic::{Basic, Info};
use crate::compare::{Compare, In};
use crate::id::TypeId;
use crate::nesting::Nesting;
use crate::store::Store;
use crate::terms::Terms;
use crate::types::{Term, Type};
use crate::typeset::{TOP, TypeSet};
use crate::under::{as_named, unalias, under};

/// Whether `typ` is not the invalid type, as Go's `isValid`.
#[must_use]
#[inline]
pub fn is_valid(store: &Store, typ: TypeId) -> bool {
    unalias(store, typ) != Basic::Invalid.id()
}

/// Whether the underlying type of `typ` is a basic type with one of the
/// flags `info`, as Go's `isBasic`: `is_basic(store, typ, Info::NUMERIC)`
/// is Go's `isNumeric`. It is false for a type parameter.
#[must_use]
pub fn is_basic(store: &Store, typ: TypeId, info: Info) -> bool {
    let node = under(store, typ).map(|under| store.types.get(under));
    matches!(node, Some(Type::Basic(basic)) if basic.info().any(info))
}

/// As [`is_basic`], and for a type parameter whether it holds for every
/// type of its type set, as Go's `allBasic`: with `Info::NUMERIC` it is
/// Go's `allNumeric`.
#[must_use]
pub fn all_basic(store: &Store, typ: TypeId, info: Info) -> bool {
    if let Type::Basic(basic) = store.types.get(typ) {
        return basic.info().any(info);
    }
    let set = specific(&mut Compare::new(store), In::plain(typ));
    set.map_or_else(
        || is_basic(store, typ, info),
        |set| {
            let terms = set.terms.terms();
            !terms.is_empty() && terms.iter().all(|term| is_basic(store, term.at.typ, info))
        },
    )
}

/// Whether `typ` has a name, as Go's `hasName`: a predeclared type, a
/// defined type or a type parameter.
#[must_use]
pub fn has_name(store: &Store, typ: TypeId) -> bool {
    matches!(
        store.types.get(unalias(store, typ)),
        Type::Basic(_) | Type::Named(_) | Type::TypeParam(_)
    )
}

/// Whether `typ` is a type literal, as Go's `isTypeLit`: no defined type
/// and no type parameter.
#[must_use]
pub fn is_type_lit(store: &Store, typ: TypeId) -> bool {
    !matches!(
        store.types.get(unalias(store, typ)),
        Type::Named(_) | Type::TypeParam(_)
    )
}

/// Whether `typ` is not the type of an untyped constant, as Go's
/// `isTyped`.
#[must_use]
pub fn is_typed(store: &Store, typ: TypeId) -> bool {
    !matches!(store.types.get(typ), Type::Basic(basic) if basic.info().any(Info::UNTYPED))
}

/// Whether `typ` is the type of an untyped number, as Go's
/// `isUntypedNumeric`.
#[must_use]
pub fn is_untyped_numeric(store: &Store, typ: TypeId) -> bool {
    !is_typed(store, typ) && is_basic(store, typ, Info::NUMERIC)
}

/// Whether the underlying type of `typ` is an interface, as Go's
/// `IsInterface`. It is true for a type parameter.
#[must_use]
pub fn is_interface(store: &Store, typ: TypeId) -> bool {
    let node = under(store, typ).map(|under| store.types.get(under));
    matches!(node, Some(Type::Interface(_)))
}

/// Whether `typ` is a type parameter, as Go's `isTypeParam`.
#[must_use]
pub fn is_type_param(store: &Store, typ: TypeId) -> bool {
    matches!(store.types.get(unalias(store, typ)), Type::TypeParam(_))
}

/// Whether `typ` is a generic type that has no type arguments, as Go's
/// `isGeneric`: an alias or a defined type with type parameters.
///
/// Nearly every type that is asked is no name, and that answer is
/// built into the caller.
#[must_use]
#[inline]
pub fn is_generic(store: &Store, typ: TypeId) -> bool {
    matches!(store.types.get(typ), Type::Alias(_) | Type::Named(_)) && has_type_params(store, typ)
}

/// Whether the alias or defined type `typ` is generic.
fn has_type_params(store: &Store, typ: TypeId) -> bool {
    let types = &store.types;
    if let Type::Alias(alias) = types.get(typ)
        && types
            .alias(alias)
            .is_some_and(|alias| !alias.tparams.is_empty() && alias.targs.is_empty())
    {
        return true;
    }
    let named = as_named(store, typ).and_then(|named| types.named(named));
    named.is_some_and(|named| !named.tparams.is_empty())
}

/// The untyped types of constants and the type each gets where nothing
/// else decides.
const DEFAULTS: [(Basic, Basic); 6] = [
    (Basic::UntypedBool, Basic::Bool),
    (Basic::UntypedInt, Basic::Int),
    (Basic::UntypedRune, Basic::Rune),
    (Basic::UntypedFloat, Basic::Float64),
    (Basic::UntypedComplex, Basic::Complex128),
    (Basic::UntypedString, Basic::String),
];

/// The type a constant of the untyped type `typ` gets where nothing
/// else decides, as Go's `Default`. Another type is its own default.
#[must_use]
pub fn default_type(store: &Store, typ: TypeId) -> TypeId {
    let Type::Basic(basic) = store.types.get(typ) else {
        return typ;
    };
    let default = DEFAULTS.iter().find(|(untyped, _)| *untyped == basic);
    default.map_or(typ, |(_, typed)| typed.id())
}

/// The larger of two untyped numeric types, as Go's `maxType`: the one
/// that is later in integer, rune, floating-point, complex. Of one type
/// twice it is that type, and of any other two none.
#[must_use]
pub fn max_type(store: &Store, x: TypeId, y: TypeId) -> Option<TypeId> {
    if x == y {
        return Some(x);
    }
    let number = |typ| {
        if let Type::Basic(basic) = store.types.get(typ)
            && is_untyped_numeric(store, typ)
        {
            Some(basic.kind_number())
        } else {
            None
        }
    };
    let (first, second) = (number(x)?, number(y)?);
    Some(if first > second { x } else { y })
}

/// Whether values of the type `typ` can be compared, as Go's
/// `Comparable`.
#[must_use]
pub fn comparable(store: &Store, typ: TypeId) -> bool {
    if let Type::Basic(basic) = store.types.get(typ) {
        // Asked for every comparison, mostly of basic types.
        return basic != Basic::UntypedNil;
    }
    let mut cx = Compare::new(store);
    comparable_type(&mut cx, In::plain(typ), true, &mut Nesting::default())
}

/// The type of the first field that keeps values of the struct type
/// `typ` from being compared.
///
/// It is what Go's `comparableType` names in `struct containing T
/// cannot be compared`. None for a type that is no struct and for a
/// struct that can be compared.
///
/// As in Go, a type that is met again on the way counts as
/// comparable, so the field named is not always the first whose type
/// cannot be compared by itself.
#[must_use]
pub fn incomparable_field(store: &Store, typ: TypeId) -> Option<TypeId> {
    let mut cx = Compare::new(store);
    let mut seen = Nesting::default();
    let at = In::plain(typ);
    seen.insert(at);
    let under = cx.under(at)?;
    let Type::Struct(fields) = store.types.get(under.typ) else {
        return None;
    };
    let fields = fields.fields.of(&store.types.pools().objs);
    fields.iter().find_map(|&field| {
        let typ = under.part(store.objects.get(field)?.typ)?;
        (!comparable_type(&mut cx, typ, true, &mut seen)).then_some(typ.typ)
    })
}

/// Whether nil is a value of the type `typ`, as Go's `hasNil`.
#[must_use]
pub fn has_nil(store: &Store, typ: TypeId) -> bool {
    nil_in(&mut Compare::new(store), In::plain(typ))
}

/// The type set of a type parameter, whose terms Go's `typeset` goes
/// through, and none for another type. Every type is no term. A set
/// that the store keeps is read where it is.
pub fn specific<'s>(cx: &mut Compare<'s>, at: In) -> Option<Cow<'s, TypeSet>> {
    if !cx.is_type_param(at) {
        return None;
    }
    let interface = cx.interface(at);
    Some(interface.map_or(Cow::Borrowed(&TOP), |(interface, env)| {
        cx.interface_set(interface, env)
    }))
}

/// The terms of the type set of the type parameter `typ`, which Go's
/// `typeset` goes through, and none for another type. No term stands
/// for a set without specific types: every type, or none.
#[must_use]
pub fn specific_terms(store: &Store, typ: TypeId) -> Option<Vec<Term>> {
    let set = specific(&mut Compare::new(store), In::plain(typ))?;
    let terms = set.terms.terms().iter();
    Some(
        terms
            .map(|term| Term {
                tilde: term.tilde,
                typ: term.at.typ,
            })
            .collect(),
    )
}

/// Whether every type of a type set is comparable, as Go's
/// `_TypeSet.IsComparable`.
pub fn set_comparable(cx: &mut Compare<'_>, set: &TypeSet, seen: &mut Nesting<In>) -> bool {
    if set.terms.is_all() {
        return set.comparable;
    }
    let terms = set.terms.terms();
    !terms.is_empty()
        && terms
            .iter()
            .all(|term| comparable_type(cx, term.at, false, seen))
}

/// Whether values of a type can be compared, as Go's `comparableType`.
/// With `dynamic` an interface is comparable whatever its type set is.
pub fn comparable_type(
    cx: &mut Compare<'_>,
    at: In,
    dynamic: bool,
    seen: &mut Nesting<In>,
) -> bool {
    if !seen.insert(at) {
        return true;
    }
    let Some(under) = cx.under(at) else {
        return false;
    };
    let store = cx.store();
    match store.types.get(under.typ) {
        Type::Basic(basic) => basic != Basic::UntypedNil,
        Type::Pointer(_) | Type::Chan(_) => true,
        Type::Struct(fields) => {
            let fields = fields.fields.of(&store.types.pools().objs);
            fields.iter().all(|&field| {
                let typ = store.objects.get(field).and_then(|field| field.typ);
                let Some(typ) = under.part(typ) else {
                    // Go asks the type of the field for its underlying type.
                    cx.fail();
                    return false;
                };
                comparable_type(cx, typ, dynamic, seen)
            })
        }
        Type::Array(array) => comparable_type(cx, under.inner(array.elem), dynamic, seen),
        Type::Interface(interface) => {
            if dynamic && !cx.is_type_param(at) {
                return true;
            }
            let set = cx.interface_set(interface, under.env);
            set_comparable(cx, &set, seen)
        }
        Type::Slice(_)
        | Type::Map(_)
        | Type::Tuple(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Signature(_)
        | Type::Named(_)
        | Type::Alias(_) => false,
    }
}

/// Whether nil is a value of every type of the terms of a type
/// parameter. Go asks the underlying type of a term without a tilde,
/// and a term with one is of a type that is its own.
fn nil_in_each(cx: &mut Compare<'_>, terms: &Terms) -> bool {
    let terms = terms.terms();
    !terms.is_empty()
        && terms.iter().all(|term| {
            let typ = cx.under(term.at);
            typ.is_some_and(|typ| nil_in(cx, typ))
        })
}

/// Whether nil is a value of a type, as Go's `hasNil`.
pub fn nil_in(cx: &mut Compare<'_>, at: In) -> bool {
    let Some(under) = cx.under(at) else {
        return false;
    };
    match cx.store().types.get(under.typ) {
        Type::Basic(basic) => basic == Basic::UnsafePointer,
        Type::Slice(_) | Type::Pointer(_) | Type::Signature(_) | Type::Map(_) | Type::Chan(_) => {
            true
        }
        Type::Interface(_) => specific(cx, at).is_none_or(|set| nil_in_each(cx, &set.terms)),
        Type::Array(_)
        | Type::Tuple(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Named(_)
        | Type::Alias(_) => false,
    }
}
