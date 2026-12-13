//! Expanding an instance: its right-hand side is that of the generic
//! type with the type arguments in place, and its underlying type is
//! found from there. Go's `Named.unpack`, `expandRHS` and
//! `resolveUnderlying`.
//!
//! Go expands an instance when its underlying type is first asked for.
//! A question here reads a store it cannot change, so it notes the
//! instance it needed and answers without it. [`settled`] expands what
//! was noted and asks again.

use crate::basic::Basic;
use crate::compare::Compare;
use crate::id::{InstRef, TypeId, append};
use crate::instance::{Entry, Instance, Need};
use crate::instantiate::update;
use crate::late;
use crate::methods::{expand_method, expand_methods};
use crate::store::Store;
use crate::subst::{Subst, replace_receivers, set_methods};
use crate::tparams::type_params;
use crate::typehash::instance_hash;
use crate::types::{Interface, Named, Places, Type};
use crate::typeset::type_set;

/// Asks `ask` until its answer needed no instance that is not expanded,
/// and expands what it needed in between: the answer is the one that Go
/// gives, which expands on the way.
///
/// Nearly every question needs nothing: it costs a look at what is
/// wanted before and after.
#[inline]
pub fn settled<R, F: FnMut(&Store) -> R>(store: &mut Store, mut ask: F) -> R {
    if store.instances.begin() {
        store.types.forget_held();
    }
    let mut answer = ask(store);
    while store.instances.wants() && fulfil(store) {
        answer = ask(store);
    }
    answer
}

/// Makes what the last question needed of an instance: its underlying
/// type or a method. `false` when it needed nothing, or a method
/// whose declaration a checker has to read first.
///
/// What cannot be made is marked so, and is not wanted again.
#[cold]
#[inline(never)]
pub fn fulfil(store: &mut Store) -> bool {
    // The type sets that were computed without what is made now are
    // computed again.
    store.types.forget_held();
    match store.instances.take_wanted() {
        None => return false,
        Some(Need::Under(typ)) => drop(expand(store, typ)),
        Some(Need::Methods(typ)) => expand_methods(store, typ),
        Some(Need::Method(typ, index)) => drop(expand_method(store, typ, index)),
        Some(Need::Bound(param)) => drop(late::settle_bound(store, param)),
    }
    // A method that waits for its declaration ends the asking: only
    // a checker can read it.
    !store.instances.waits()
}

/// Computes the type set of the interface `interface`, as Go does for
/// one it makes without a checker. `false` where Go panics.
pub fn complete(store: &mut Store, interface: TypeId) -> bool {
    settled(store, |store| {
        type_set(store, interface).is_none_or(|set| !set.broken)
    })
}

/// The underlying type of the defined type `typ`, as Go's
/// `Named.Underlying`: found from the right-hand sides, with every
/// instance on the way unpacked, and kept by every defined type on
/// the way.
///
/// `None` for what has none and where Go panics or never ends.
pub fn expand(store: &mut Store, typ: TypeId) -> Option<TypeId> {
    let Type::Named(at) = store.types.get(typ) else {
        return None;
    };
    let named = store.types.named(at)?;
    if named.underlying.is_some() {
        return named.underlying;
    }
    let under = resolved(store, typ);
    if under.is_none()
        && let Some(instance) = named.inst.and_then(|inst| store.instances.get_mut(inst))
    {
        // What has no answer is not asked again.
        instance.failed = true;
    }
    under
}

/// Gives the instance `typ` the right-hand side of the generic type
/// with the type arguments in place, as Go's `Named.unpack`. A type
/// that is no instance, or has one already, is left as it is.
///
/// `false` where Go panics, and for an expansion that is too deep.
/// One that is too deep through instances that each made the next
/// never ends in Go, and the types are stuck.
pub fn unpack(store: &mut Store, typ: TypeId) -> bool {
    let Some(named) = store.types.defined(typ) else {
        return false;
    };
    let packed = named.rhs.is_none() && named.underlying.is_none();
    let Some(inst) = named.inst.filter(|_| packed) else {
        return true;
    };
    let Some(instance) = store.instances.get(inst) else {
        return false;
    };
    if instance.failed {
        // What Go panicked for is not tried again.
        return false;
    }
    if store.instances.runs(inst) {
        // Go holds the lock of an instance while it unpacks it, and
        // waits for that lock here without end.
        store.types.stick();
        return false;
    }
    let entered = store.instances.enter(inst);
    if !entered && store.instances.each_made_the_next() {
        // Go makes larger and larger instances here for longer than
        // anyone waits, and then its stack overflows.
        store.types.stick();
    }
    let apart = store.instances.work(instance.live);
    // What the substitution makes is asked for where the instance is.
    let at = store.instances.at(instance.pos);
    let rhs = entered.then(|| expanded(store, typ, (inst, instance)));
    store.instances.at(at);
    store.instances.resume(apart);
    store.instances.leave();
    let rhs = rhs.flatten();
    if let Some(instance) = store.instances.get_mut(inst) {
        instance.failed = rhs.is_none();
    }
    if let Type::Named(at) = store.types.get(typ)
        && let Some(named) = store.types.named_mut(at)
    {
        named.rhs = rhs;
    }
    if rhs.is_none() && entered && store.instances.checking() {
        // The checker that is at work does not come back in Go.
        store.types.stick();
    }
    rhs.is_some()
}

/// The right-hand side of the instance `typ`: Go's `expandRHS`. `None`
/// where Go panics.
fn expanded(
    store: &mut Store,
    typ: TypeId,
    (inst, instance): (InstRef, Instance),
) -> Option<TypeId> {
    let Instance { orig, targs, .. } = instance;
    // What it was made from may be an instance too.
    unpack(store, orig);
    let ctxt = instance.ctxt.or_else(|| store.instances.new_context())?;
    store.instances.get_mut(inst)?.ctxt = Some(ctxt);
    let pool = &store.types.pools().types;
    let tparams = type_params(store, orig).of(pool).to_vec();
    let targs = targs.of(pool).to_vec();
    if tparams.len() != targs.len() {
        return Some(Basic::Invalid.id());
    }
    // The context knows the instance from here on, so that the type is
    // found when it is inside itself.
    let hash = settled(store, |store| {
        instance_hash(&mut Compare::new(store), orig, &targs)
    })?;
    let entry = Entry {
        orig,
        targs: instance.targs,
        instance: typ,
    };
    if update(store, ctxt, hash, entry) != typ {
        return None;
    }
    // Go substitutes in the right-hand side of the declaration, which
    // a type that no checker declared has as its underlying type.
    let generic = store.types.defined(orig)?;
    let rhs = generic.rhs.or(generic.underlying)?;
    // A checker finds the instances that the substitution makes in
    // its own context.
    let within = store.instances.checker().unwrap_or(ctxt);
    let mut subst = Subst::new(store, (&tparams, &targs), Some(typ), within);
    let new = subst.typ(rhs);
    if subst.broken() {
        return None;
    }
    received(store, (orig, typ), (rhs, new))
}

/// The methods of an interface that have the generic type `orig` for a
/// receiver get the instance `typ`: in the interface `new` that the
/// substitution made, or in a new one when it made none.
fn received(
    store: &mut Store,
    (orig, typ): (TypeId, TypeId),
    (rhs, new): (TypeId, TypeId),
) -> Option<TypeId> {
    let Type::Interface(at) = store.types.get(new) else {
        return Some(new);
    };
    let interface = store.types.interface(at);
    let mut methods = interface.methods.of(&store.types.pools().objs).to_vec();
    if !replace_receivers(store, &mut methods, orig, typ) {
        return Some(new);
    }
    let live = store.instances.checker().is_some();
    let made = if new == rhs {
        // Go makes this one without the places of its elements.
        let crafted = store.types.push_interface(Interface {
            implicit: false,
            places: Places::Absent,
            live,
            ..interface
        });
        store.instances.needs_cleanup(crafted);
        crafted
    } else {
        store.types.forget_set(at);
        new
    };
    let methods = append(&mut store.types.pools_mut().objs, &methods);
    set_methods(store, made, methods);
    // A checker computes the type set when it cleans up.
    (live || complete(store, made)).then_some(made)
}

/// The generic type of the instance `named` that is not unpacked yet,
/// with the right-hand side that its type arguments are put into, if
/// that is a defined type: the instance then stands for an instance
/// of that type's generic type, whatever the type arguments are.
fn source(store: &Store, named: Named) -> Option<(TypeId, TypeId)> {
    let inst = named.inst.filter(|_| named.rhs.is_none())?;
    let orig = store.instances.get(inst)?.orig;
    let generic = store.types.defined(orig)?;
    let rhs = generic.rhs.or(generic.underlying)?;
    matches!(store.types.get(rhs), Type::Named(_)).then_some((orig, rhs))
}

/// Follows the right-hand sides from the defined type `typ` to a type
/// that is no name, unpacking each instance on the way, and gives
/// every defined type on the way that type to keep: Go's
/// `resolveUnderlying`, which the questions of `late.rs` do for the
/// types that need nothing unpacked.
///
/// The right-hand side of a generic type says which generic type the
/// next instance on the way is of, whatever the type arguments. So a
/// way that unpacks a second instance of one generic type has no end
/// (`type T[P any] T[[]P]`), and Go never comes back from it.
fn resolved(store: &mut Store, mut typ: TypeId) -> Option<TypeId> {
    // Nearly every way is one defined type long: it gets no list.
    let mut first = None;
    let mut path = Vec::new();
    let mut unpacked = Vec::new();
    let under = loop {
        let node = store.types.get(typ);
        if let Type::Alias(at) = node {
            let Some(actual) = late::actual(&store.types, at) else {
                // Go never ends on an alias that stands for nothing.
                store.types.stick();
                return None;
            };
            typ = actual;
            continue;
        }
        let Type::Named(at) = node else {
            break typ;
        };
        let named = store.types.named(at)?;
        if let Some(under) = named.underlying.or_else(|| store.types.late_under(at)) {
            break under;
        }
        let source = source(store, named);
        let met = first == Some(at) || path.contains(&at);
        if met || source.is_some_and(|source| unpacked.contains(&source)) {
            // Names that lead back to themselves, or instances that
            // each stand for another of the same generic type: Go
            // never ends.
            store.types.stick();
            return None;
        }
        if first.is_some() {
            path.push(at);
        }
        first = first.or(Some(at));
        unpacked.extend(source);
        if named.inst.is_some() && !unpack(store, typ) {
            return None;
        }
        let Some(rhs) = store.types.named(at)?.rhs else {
            // Go asserts that a type has a right-hand side.
            store.types.stick();
            return None;
        };
        typ = rhs;
    };
    for at in first.into_iter().chain(path) {
        store.types.named_mut(at)?.underlying = Some(under);
    }
    Some(under)
}
