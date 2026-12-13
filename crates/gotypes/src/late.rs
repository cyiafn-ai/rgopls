//! The types that a declaration of a checker gets late: Go's `unalias`
//! and `Named.resolveUnderlying`.
//!
//! A checker makes a defined type or an alias before it has read the
//! right-hand side of the declaration, so that the type can be inside
//! itself. What the type stands for is found when it is first asked
//! for and kept from then on, also when the right-hand side changes
//! later: the checker makes the right-hand side of a type that is
//! inside itself invalid, and a type that was used before stays what
//! it was.

use crate::arena::Types;
use crate::basic::Basic;
use crate::construct::{declare, set_constraint};
use crate::expand::expand;
use crate::id::{AliasRef, NamedRef, ObjId, TypeId};
use crate::instance::Need;
use crate::store::Store;
use crate::types::{Alias, Named, Type, TypeParam};

/// The type that the alias at `at` stands for, as Go's `unalias`. None
/// is Go's nil: an alias on the way has no right-hand side yet.
pub fn actual(types: &Types, at: AliasRef) -> Option<TypeId> {
    let alias = types.alias(at)?;
    if let Some(actual) = alias.actual.or_else(|| types.late_actual(at)) {
        return Some(actual);
    }
    let mut typ = alias.rhs?;
    while let Type::Alias(next) = types.get(typ) {
        typ = types.alias(next)?.rhs?;
    }
    types.keep_actual(at, typ);
    Some(typ)
}

/// The underlying type of the defined type `typ`, kept at `at`, as
/// Go's `resolveUnderlying`: the end of the right-hand sides, which every
/// defined type on the way keeps.
///
/// None while a type on the way has no right-hand side yet, where Go
/// panics, and for names that lead back to themselves, where Go never
/// ends. None too when an instance on the way has no underlying type
/// yet: it is noted as wanted, and [`crate::settled`] gives it one.
#[inline]
pub fn under(store: &Store, at: NamedRef, typ: TypeId) -> Option<TypeId> {
    // Most questions are about a type that was asked about before.
    if let Some(kept) = store.types.late_under(at) {
        return Some(kept);
    }
    let found = walk(store, typ, None)?;
    walk(store, typ, Some(found))
}

/// Follows the right-hand sides from the defined type `typ` to a type
/// that is no name or to a defined type that knows its underlying
/// type, and gives every defined type before that `keep`.
///
/// Where Go does not come back, the types are stuck: at a type of a
/// checker without a right-hand side Go panics, and after an alias
/// without one or names in a ring it never ends.
fn walk(store: &Store, mut typ: TypeId, keep: Option<TypeId>) -> Option<TypeId> {
    let types = &store.types;
    for _ in 0..=types.defined_len() {
        let Type::Named(at) = types.get(typ) else {
            return Some(typ);
        };
        let named = types.named_at(at)?;
        if let Some(under) = named.underlying.or_else(|| types.late_under(at)) {
            return Some(under);
        }
        if let Some(inst) = named.inst {
            // Only a store that can be written unpacks an instance.
            if store.instances.get(inst).is_some_and(|inst| !inst.failed) {
                store.instances.want(Need::Under(typ));
            }
            return None;
        }
        let Some(rhs) = named.rhs else {
            if types.awaits_under(at) {
                types.stick();
            }
            return None;
        };
        if let Some(under) = keep {
            types.keep_under(at, under);
        }
        typ = rhs;
        if let Type::Alias(alias) = types.get(rhs) {
            let Some(actual) = actual(types, alias) else {
                break;
            };
            typ = actual;
        }
    }
    types.stick();
    None
}

/// Finds what the type `typ` has under it, for a declared type to
/// keep it from now on, as a call of Go's `Underlying` does.
///
/// A checker asks where Go's asks and does nothing with the answer, so
/// that a type which is found to be inside itself later is what it is
/// in Go.
#[inline]
pub fn resolve_under(store: &Store, typ: TypeId) {
    // Nearly every type asked about is no name and has nothing to keep.
    if matches!(store.types.get(typ), Type::Named(_) | Type::Alias(_)) {
        resolve_name(store, typ);
    }
}

/// [`resolve_under`] for the defined type or alias `typ`, with its
/// underlying type.
///
/// None where that is not known yet, and for an alias of what is no
/// defined type: [`crate::under()`] answers those.
#[must_use]
pub fn resolved_under(store: &Store, typ: TypeId) -> Option<TypeId> {
    resolve_name(store, typ)
}

/// [`resolve_under`] for a defined type or an alias.
#[inline(never)]
fn resolve_name(store: &Store, typ: TypeId) -> Option<TypeId> {
    let typ = if let Type::Alias(at) = store.types.get(typ) {
        actual(&store.types, at)
    } else {
        Some(typ)
    };
    if let Some((typ, Type::Named(at))) = typ.map(|typ| (typ, store.types.get(typ))) {
        return under(store, at, typ);
    }
    None
}

/// Finds what the type `typ` stands for if it is an alias, for the
/// alias to keep it from now on: what a call of Go's `Unalias` does
/// besides answering.
#[inline]
pub fn resolve_alias(store: &Store, typ: TypeId) {
    if let Type::Alias(at) = store.types.get(typ) {
        actual(&store.types, at);
    }
}

/// Adds the defined type that `obj` declares before its right-hand side
/// is read, as the `newNamed` of Go's checker. [`set_rhs`] gives it one.
pub fn declare_named(store: &mut Store, obj: ObjId) -> TypeId {
    let named = store.types.push_named(Named::of(obj, None));
    if let Type::Named(at) = store.types.get(named) {
        store.types.await_under(at);
    }
    declare(store, obj, named);
    named
}

/// Adds the alias that `obj` declares before its right-hand side is
/// read, as the `newAlias` of Go's checker. [`set_rhs`] gives it one.
pub fn declare_alias(store: &mut Store, obj: ObjId) -> TypeId {
    let alias = store.types.push_alias(Alias {
        rhs: None,
        actual: None,
        ..Alias::of(obj, Basic::Invalid.id(), Basic::Invalid.id())
    });
    store.types.await_actual();
    declare(store, obj, alias);
    alias
}

/// Adds the type parameter that `obj` declares before its constraint
/// is read, as the `declareTypeParam` of Go's checker: the invalid
/// type stands for the constraint until [`set_bound`] gives it one.
pub fn declare_type_param(store: &mut Store, obj: ObjId) -> TypeId {
    let new = TypeParam {
        obj,
        index: TypeParam::UNBOUND,
        bound: Some(Basic::Invalid.id()),
        checked: true,
    };
    let param = store.types.push(Type::TypeParam(new));
    declare(store, obj, param);
    param
}

/// Sets the constraint of the type parameter `param` of a checker as
/// it is written. [`settle_bound`] makes an interface of it when
/// something asks.
pub fn set_bound(store: &mut Store, param: TypeId, bound: TypeId) {
    if let Type::TypeParam(old) = store.types.get(param) {
        let new = TypeParam {
            bound: Some(bound),
            ..old
        };
        store.types.set(param, Type::TypeParam(new));
    }
}

/// Makes the constraint of the type parameter `param` of a checker
/// the interface that it stands for and computes its type set, as
/// Go's `TypeParam.iface`. `false` where Go panics.
///
/// Go calls it when the underlying type of the type parameter is
/// first asked for and in its `cleanup`.
pub fn settle_bound(store: &mut Store, param: TypeId) -> bool {
    let Type::TypeParam(TypeParam {
        bound: Some(bound), ..
    }) = store.types.get(param)
    else {
        return false;
    };
    set_constraint(store, param, bound)
}

/// Sets the right-hand side of the declaration of `typ`, a defined type
/// or an alias of a checker: Go's `fromRHS`. What the type was found to
/// stand for before stays.
pub fn set_rhs(store: &mut Store, typ: TypeId, rhs: TypeId) {
    let node = store.types.get(typ);
    if let Type::Named(at) = node
        && let Some(named) = store.types.named_mut(at)
    {
        named.rhs = Some(rhs);
    } else if let Type::Alias(at) = node
        && let Some(alias) = store.types.alias_mut(at)
    {
        alias.rhs = Some(rhs);
    }
}

/// Finds what the defined type or alias `typ` of a checker stands for
/// and keeps it for good, as the `cleanup` of Go's checker.
pub fn settle_declared(store: &mut Store, typ: TypeId) {
    let node = store.types.get(typ);
    if let Type::Named(at) = node {
        // Every defined type on the way keeps what is found.
        let under = expand(store, typ);
        if let Some(named) = store.types.named_mut(at) {
            named.underlying = named.underlying.or(under);
        }
    } else if let Type::Alias(at) = node {
        let actual = actual(&store.types, at);
        if let Some(alias) = store.types.alias_mut(at) {
            alias.actual = alias.actual.or(actual);
        }
    }
}
