//! Questions about types as a running checker asks them.
//!
//! A type can be an instance of a generic type that is not expanded
//! yet. Go expands it inside the question; `gotypes` answers a plain
//! question without it and notes what it needed. Each function here
//! asks its question of `gotypes` until it needed nothing, with
//! [`settled`], so the answer is Go's.
//!
//! A lookup can find a method of an instance, which the instance
//! makes from the method of its generic type. Go's `expandMethod`
//! checks the declaration of that method first. `gotypes` cannot, and
//! ends the question there: the lookups here take the checker, check
//! the declaration and ask again ([`with_methods`]).

use gotypes::{
    Basic, Info, Lookup, Missing, NoCommon, PkgId, Store, Term, Type, TypeId, TypeSet, Unmet,
    identical_at_once, is_type_param, settled,
};

use crate::built::Unchecked;
use crate::checker::Checker;
use crate::decl::{decl_of, obj_decl, type_of};

/// Asks `ask` until no instance waits for the declaration of a method
/// of its generic type, and checks each declaration that one waits
/// for in between, as Go does inside the question.
fn with_methods<R, F: FnMut(&mut Store) -> R>(check: &mut Checker<'_>, mut ask: F) -> R {
    loop {
        let answer = ask(check.store);
        let Some(method) = check.store.instances.take_awaited() else {
            return answer;
        };
        if let Some(decl) = decl_of(check, method) {
            obj_decl(check, decl);
        }
        if type_of(check, method).is_none() {
            // Nothing here declares the method: asking again would
            // wait for it again.
            check.decline(Unchecked::Syntax);
            return answer;
        }
    }
}

/// The basic type that `typ` is, if it is one. A question about a
/// basic type meets no instance, and most questions of a checker are
/// about one: they are answered without [`settled`].
#[inline]
fn basic(store: &Store, typ: TypeId) -> Option<Basic> {
    if let Type::Basic(basic) = store.types.get(typ) {
        Some(basic)
    } else {
        None
    }
}

/// The underlying type of `typ`: Go's `under`.
#[inline]
pub fn under(store: &mut Store, typ: TypeId) -> Option<TypeId> {
    if basic(store, typ).is_some() {
        return Some(typ);
    }
    settled(store, |store| gotypes::under(store, typ))
}

/// Whether `typ` is a basic type of one of the kinds `info`: Go's
/// `isBasic`.
#[inline]
pub fn is_basic(store: &mut Store, typ: TypeId, info: Info) -> bool {
    if let Some(basic) = basic(store, typ) {
        return basic.info().any(info);
    }
    settled(store, |store| gotypes::is_basic(store, typ, info))
}

/// Whether `typ`, or every type of its type set, is a basic type of
/// one of the kinds `info`: Go's `allBasic`.
#[inline]
pub fn all_basic(store: &mut Store, typ: TypeId, info: Info) -> bool {
    if let Some(basic) = basic(store, typ) {
        return basic.info().any(info);
    }
    settled(store, |store| gotypes::all_basic(store, typ, info))
}

/// The terms of the type set of the type parameter `typ`, and none
/// for another type: what Go's `typeset` and `TypeParam.is` go
/// through. No term stands for a set without specific types, where
/// Go asks once with nil.
#[inline]
pub fn specific(store: &mut Store, typ: TypeId) -> Option<Vec<Term>> {
    if !is_type_param(store, typ) {
        return None;
    }
    settled(store, |store| gotypes::specific_terms(store, typ))
}

/// What is under each type that Go's `underIs` asks about.
pub enum Unders {
    /// What is under a type that is no type parameter.
    One(Option<TypeId>),
    /// What is under each type of the type set of a type parameter,
    /// or none alone for a type set without specific types.
    Each(Vec<Option<TypeId>>),
}

impl Unders {
    /// The types in Go's order.
    pub fn as_slice(&self) -> &[Option<TypeId>] {
        match self {
            Self::One(under) => std::slice::from_ref(under),
            Self::Each(unders) => unders,
        }
    }
}

/// What is under `typ`, or under each type of its type set: what
/// Go's `underIs` and `typeset` go through.
#[inline]
pub fn unders(store: &mut Store, typ: TypeId) -> Unders {
    let Some(terms) = specific(store, typ) else {
        return Unders::One(under(store, typ));
    };
    if terms.is_empty() {
        return Unders::Each(vec![None]);
    }
    let unders = terms.iter().map(|term| under(store, term.typ));
    Unders::Each(unders.collect())
}

/// The underlying type that the types of the type set of `typ`
/// share when each of them fits: Go's `commonUnder` with a
/// condition, which is asked of what is under a type.
pub fn common_under_if(
    store: &mut Store,
    typ: TypeId,
    fits: fn(Type) -> bool,
) -> Result<TypeId, NoCommon> {
    if !is_type_param(store, typ) {
        // One type alone, which most are.
        let under = under(store, typ).ok_or(NoCommon::NoSpecific)?;
        return if fits(store.types.get(under)) {
            Ok(under)
        } else {
            Err(NoCommon::Unfit(typ))
        };
    }
    settled(store, |store| gotypes::common_under_if(store, typ, fits))
}

/// The underlying type that the types of the type set of `typ`
/// share, if they share one: Go's `commonUnder` without a condition.
#[inline]
pub fn common_under(store: &mut Store, typ: TypeId) -> Option<TypeId> {
    if !is_type_param(store, typ) {
        return under(store, typ);
    }
    settled(store, |store| gotypes::common_under(store, typ).ok())
}

/// Whether `x` and `y` are identical: Go's `Identical`.
#[inline]
pub fn identical(store: &mut Store, x: TypeId, y: TypeId) -> bool {
    if let Some(same) = identical_at_once(store, x, y) {
        return same;
    }
    settled(store, |store| gotypes::identical(store, x, y))
}

/// Whether `typ` is an interface: Go's `IsInterface`.
#[inline]
pub fn is_interface(store: &mut Store, typ: TypeId) -> bool {
    if basic(store, typ).is_some() {
        return false;
    }
    settled(store, |store| gotypes::is_interface(store, typ))
}

/// Whether `nil` is a value of `typ`: Go's `hasNil`.
#[inline]
pub fn has_nil(store: &mut Store, typ: TypeId) -> bool {
    settled(store, |store| gotypes::has_nil(store, typ))
}

/// Whether values of `typ` can be compared: Go's `Comparable`.
#[inline]
pub fn comparable(store: &mut Store, typ: TypeId) -> bool {
    settled(store, |store| gotypes::comparable(store, typ))
}

/// The type set of the interface `interface`.
#[inline]
pub fn type_set(store: &mut Store, interface: TypeId) -> Option<&TypeSet> {
    if settled(store, |store| gotypes::type_set(store, interface).is_none()) {
        return None;
    }
    gotypes::type_set(store, interface)
}

/// What `v` lacks to implement `t`: Go's `implements`.
pub fn unmet(store: &mut Store, v: TypeId, t: TypeId, constraint: bool) -> Option<Unmet> {
    settled(store, |store| gotypes::unmet(store, v, t, constraint))
}

/// The field or method `wanted` of `typ`: Go's `lookupFieldOrMethod`.
pub fn lookup_field_or_method(
    check: &mut Checker<'_>,
    typ: TypeId,
    addressable: bool,
    wanted: (Option<PkgId>, &str),
) -> Lookup {
    with_methods(check, |store| {
        settled(store, |store| {
            gotypes::lookup_field_or_method(store, typ, addressable, wanted)
        })
    })
}

/// The field or method `wanted` of `typ` in any case of its letters
/// with `fold`: Go's `lookupFieldOrMethodImpl` for a method that a
/// type must have.
pub fn lookup_impl(
    check: &mut Checker<'_>,
    typ: TypeId,
    wanted: (Option<PkgId>, &str),
    fold: bool,
) -> Lookup {
    with_methods(check, |store| {
        settled(store, |store| {
            gotypes::lookup_impl(store, typ, wanted, fold)
        })
    })
}

/// The field or method of `typ` whose name is `name` in other
/// letters or of another package.
pub fn lookup_any_case(
    check: &mut Checker<'_>,
    typ: TypeId,
    addressable: bool,
    name: &str,
) -> Lookup {
    with_methods(check, |store| {
        settled(store, |store| {
            gotypes::lookup_any_case(store, typ, addressable, name)
        })
    })
}

/// The method that keeps a value of the interface `v` from ever
/// having the type `t`: Go's `assertableTo`.
pub fn assertion_lacks(store: &mut Store, v: TypeId, t: TypeId) -> Option<Missing> {
    settled(store, |store| gotypes::assertion_lacks(store, v, t))
}

/// The place of the first term of `terms` that shares a type with
/// `y`: Go's `overlappingTerm`.
pub fn overlapping_term(store: &mut Store, terms: &[Term], y: Term) -> Option<usize> {
    settled(store, |store| gotypes::overlapping_term(store, terms, y))
}
