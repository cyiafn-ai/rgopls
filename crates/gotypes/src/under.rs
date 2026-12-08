//! The type behind a name: Go's `Underlying`, `Unalias` and `asNamed`.

use crate::basic::Basic;
use crate::id::{NamedRef, TypeId};
use crate::store::Store;
use crate::types::Type;

/// The type the alias chain of `typ` ends in, as Go's `Unalias`: `typ`
/// itself when it is no alias.
#[must_use]
pub fn unalias(store: &Store, typ: TypeId) -> TypeId {
    if let Type::Alias(at) = store.types.get(typ)
        && let Some(alias) = store.types.alias(at)
    {
        alias.actual
    } else {
        typ
    }
}

/// `typ` without its aliases if that is a defined type, as Go's `asNamed`.
#[must_use]
pub fn as_named(store: &Store, typ: TypeId) -> Option<NamedRef> {
    if let Type::Named(at) = store.types.get(unalias(store, typ)) {
        Some(at)
    } else {
        None
    }
}

/// The underlying type of `typ`, as Go's `Type.Underlying`. `None` for a
/// defined type that has none yet.
///
/// The underlying type of a type parameter is the interface of its
/// constraint, and of one without a constraint, none.
#[must_use]
pub fn under(store: &Store, typ: TypeId) -> Option<TypeId> {
    let actual = unalias(store, typ);
    let node = store.types.get(actual);
    if let Type::Named(named) = node {
        store.types.named(named)?.underlying
    } else if let Type::TypeParam(param) = node {
        constraint_interface(store, param.bound?)
    } else {
        Some(actual)
    }
}

/// The interface of the constraint `bound` of a type parameter, as Go's
/// `TypeParam.iface` gives it without making one. `None` when Go would
/// make one.
pub fn constraint_interface(store: &Store, bound: TypeId) -> Option<TypeId> {
    if let Type::TypeParam(_) = store.types.get(unalias(store, bound)) {
        return Some(store.universe.empty_interface);
    }
    let underlying = under(store, bound)?;
    if matches!(store.types.get(underlying), Type::Interface(_)) {
        return Some(underlying);
    }
    (underlying == Basic::Invalid.id()).then_some(store.universe.empty_interface)
}
