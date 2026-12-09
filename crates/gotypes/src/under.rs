//! The type behind a name: Go's `Underlying`, `Unalias` and `asNamed`.

use crate::compare::{Compare, In};
use crate::id::{NamedRef, TypeId};
use crate::store::Store;
use crate::types::{Named, Type};

/// The type the alias chain of `typ` ends in, as Go's `Unalias`: `typ`
/// itself when it is no alias.
///
/// Only an alias is read further: the checker asks about another type
/// nearly always, and is answered at once.
#[must_use]
#[inline]
pub fn unalias(store: &Store, typ: TypeId) -> TypeId {
    if matches!(store.types.get(typ), Type::Alias(_)) {
        opened(store, typ)
    } else {
        typ
    }
}

/// [`unalias`] for an alias.
#[inline(never)]
fn opened(store: &Store, typ: TypeId) -> TypeId {
    Compare::new(store).open(In::plain(typ)).typ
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

/// `typ` without its aliases and the defined type that it is, if it is
/// one. A type that is no alias is read once.
pub fn as_defined(store: &Store, typ: TypeId) -> Option<(TypeId, &Named)> {
    let node = store.types.get(typ);
    if let Type::Named(at) = node {
        return Some((typ, store.types.named_at(at)?));
    }
    if matches!(node, Type::Alias(_)) {
        return behind_alias(store, typ);
    }
    None
}

/// [`as_defined`] for an alias.
#[inline(never)]
fn behind_alias(store: &Store, alias: TypeId) -> Option<(TypeId, &Named)> {
    let plain = unalias(store, alias);
    let Type::Named(at) = store.types.get(plain) else {
        return None;
    };
    Some((plain, store.types.named_at(at)?))
}

/// The underlying type of `typ`, as Go's `Type.Underlying`. `None` for a
/// defined type that has none yet.
///
/// The underlying type of a type parameter is the interface of its
/// constraint, and of one without a constraint, none. A basic type
/// is its own and is answered at once.
#[must_use]
pub fn under(store: &Store, typ: TypeId) -> Option<TypeId> {
    if matches!(store.types.get(typ), Type::Basic(_)) {
        return Some(typ);
    }
    let under = Compare::new(store).under(In::plain(typ));
    under.map(|under| under.typ)
}

/// The interface of the constraint `bound` of a type parameter, as Go's
/// `TypeParam.iface` gives it without making one. `None` when Go would
/// make one.
pub fn constraint_interface(store: &Store, bound: TypeId) -> Option<TypeId> {
    let interface = Compare::new(store).constraint(In::plain(bound));
    interface.map(|interface| interface.typ)
}
