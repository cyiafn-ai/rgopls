//! Expanding an instance: its underlying type is that of the generic
//! type with the type arguments in place. Go's `Named.unpack`,
//! `expandRHS` and `resolveUnderlying`.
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
use crate::types::{Interface, Type};
use crate::typeset::type_set;

/// Asks `ask` until its answer needed no instance that is not expanded,
/// and expands what it needed in between: the answer is the one that Go
/// gives, which expands on the way.
pub fn settled<R, F: FnMut(&Store) -> R>(store: &mut Store, mut ask: F) -> R {
    store.instances.begin();
    loop {
        let answer = ask(store);
        if !fulfil(store) {
            return answer;
        }
    }
}

/// Makes what the last question needed of an instance: its underlying
/// type or a method. `false` when it needed nothing.
///
/// What cannot be made is marked so, and is not wanted again.
pub fn fulfil(store: &mut Store) -> bool {
    match store.instances.take_wanted() {
        None => return false,
        Some(Need::Under(typ)) => drop(expand(store, typ)),
        Some(Need::Methods(typ)) => expand_methods(store, typ),
        Some(Need::Method(typ, index)) => drop(expand_method(store, typ, index)),
        Some(Need::Bound(param)) => drop(late::settle_bound(store, param)),
    }
    true
}

/// Computes the type set of the interface `interface`, as Go does for
/// one it makes without a checker. `false` where Go panics.
pub fn complete(store: &mut Store, interface: TypeId) -> bool {
    settled(store, |store| {
        type_set(store, interface).is_none_or(|set| !set.broken)
    })
}

/// The underlying type of the defined type `typ`, as Go's
/// `Named.Underlying`: an instance that has none yet gets it here.
///
/// `None` for what has none and where Go panics.
pub fn expand(store: &mut Store, typ: TypeId) -> Option<TypeId> {
    let Type::Named(at) = store.types.get(typ) else {
        return None;
    };
    let named = store.types.named(at)?;
    let Some(inst) = named.inst.filter(|_| named.underlying.is_none()) else {
        return named.underlying;
    };
    let instance = store.instances.get(inst)?;
    if instance.failed {
        // What Go panicked for is not tried again.
        return None;
    }
    let entered = store.instances.enter();
    let underlying = entered.then(|| expanded(store, typ, (inst, instance)));
    store.instances.leave();
    let underlying = underlying.flatten();
    store.instances.get_mut(inst)?.failed = underlying.is_none();
    store.types.named_mut(at)?.underlying = underlying;
    underlying
}

/// The underlying type of the instance `typ`. `None` where Go panics.
fn expanded(
    store: &mut Store,
    typ: TypeId,
    (inst, instance): (InstRef, Instance),
) -> Option<TypeId> {
    let Instance { orig, targs, .. } = instance;
    // What it was made from may be an instance too.
    expand(store, orig);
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
    let Type::Named(generic) = store.types.get(orig) else {
        return None;
    };
    let rhs = store.types.named(generic)?.underlying?;
    let mut subst = Subst::new(store, (&tparams, &targs), Some(typ), ctxt);
    let new = subst.typ(rhs);
    if subst.broken() {
        return None;
    }
    let new = received(store, (orig, typ), (rhs, new))?;
    resolved(store, new)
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
    let made = if new == rhs {
        store.types.push_interface(Interface {
            implicit: false,
            ..interface
        })
    } else {
        store.types.forget_set(at);
        new
    };
    let methods = append(&mut store.types.pools_mut().objs, &methods);
    set_methods(store, made, methods);
    complete(store, made).then_some(made)
}

/// Follows aliases and defined types to a type that is neither, as Go's
/// `resolveUnderlying`.
fn resolved(store: &mut Store, mut typ: TypeId) -> Option<TypeId> {
    loop {
        let node = store.types.get(typ);
        if let Type::Alias(at) = node {
            typ = late::actual(&store.types, at)?;
        } else if matches!(node, Type::Named(_)) {
            typ = expand(store, typ)?;
        } else {
            return Some(typ);
        }
    }
}
