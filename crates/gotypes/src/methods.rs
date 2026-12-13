//! The methods of a defined type: Go's `Named.NumMethods`,
//! `Named.Method` and `expandMethod`.
//!
//! An instance makes each of its methods when it is first asked for.
//! Its list of methods is empty until then and has a place for each
//! method of the type it was made from after. A place holds the object
//! of the name of the type while its method is not made, and the method
//! of that place of the type it was made from where Go panics making
//! it. Neither can be a method of the instance.

use std::borrow::Cow;

use crate::compare::Compare;
use crate::expand::unpack;
use crate::id::{List, ObjId, TypeId, append};
use crate::instance::{Instance, Need};
use crate::instantiate::instance_of;
use crate::lookup::has_ptr_recv;
use crate::store::Store;
use crate::subst::{Subst, copy_of};
use crate::types::{Named, Signature, Type};

/// How far the method at a place of a defined type is.
enum Slot {
    /// It is this one.
    Made(ObjId),
    /// An instance has not made it yet.
    NotYet,
    /// Go panics for it.
    Failed,
}

/// What the defined type `named` was made from, if it is an instance.
fn origin(store: &Store, named: Named) -> Option<(Instance, Named)> {
    let instance = store.instances.get(named.inst?)?;
    Some((instance, store.types.defined(instance.orig)?))
}

/// The methods that `named` is declared with: its own, and for an
/// instance those that the type it was made from has.
fn declared(store: &Store, named: Named) -> List<ObjId> {
    origin(store, named).map_or(named.methods, |(_, orig)| orig.methods)
}

/// How far the method at the place `at` of `named` is.
fn slot(store: &Store, named: Named, at: usize) -> Slot {
    let pool = &store.types.pools().objs;
    let own = named.methods.of(pool).get(at).copied();
    let Some((_, orig)) = origin(store, named) else {
        return own.map_or(Slot::Failed, Slot::Made);
    };
    match own {
        Some(own) if own == named.obj => Slot::NotYet,
        Some(own) if orig.methods.of(pool).get(at) == Some(&own) => Slot::Failed,
        Some(own) => Slot::Made(own),
        None if named.methods.is_empty() => Slot::NotYet,
        // The type it was made from got this method after the instance
        // had made all of its own.
        None => Slot::Failed,
    }
}

/// How many methods the defined type `named` has, as Go's
/// `Named.NumMethods`: an instance as many as what it was made from.
fn count(store: &Store, named: Named) -> u32 {
    declared(store, named).count()
}

/// The method `index` of the defined type `typ`, as Go's `Named.Method`
/// for a question, which makes nothing.
///
/// For a method that an instance has not made yet, `need` is noted as
/// wanted, and the one it is made from stands in for it.
fn method(cx: &Compare<'_>, named: Named, index: u32, need: Need) -> Option<ObjId> {
    let store = cx.store();
    let at = usize::try_from(index).ok()?;
    match slot(store, named, at) {
        Slot::Made(method) => return Some(method),
        Slot::NotYet => store.instances.want(need),
        Slot::Failed => cx.fail(),
    }
    let declared = declared(store, named);
    declared.of(&store.types.pools().objs).get(at).copied()
}

/// The methods of the defined type `typ` for a question, as Go's method
/// set asks for each: the list of a type that is no instance as it is,
/// and the methods of an instance as [`method`] has them.
pub fn listed<'s>(cx: &Compare<'s>, (typ, named): (TypeId, &Named)) -> Cow<'s, [ObjId]> {
    if named.inst.is_some() {
        return of_instance(cx, typ, *named);
    }
    Cow::Borrowed(named.methods.of(&cx.store().types.pools().objs))
}

/// [`listed`] for an instance. One that has made all its methods has
/// them in its list.
#[inline(never)]
fn of_instance<'s>(cx: &Compare<'s>, typ: TypeId, named: Named) -> Cow<'s, [ObjId]> {
    let store = cx.store();
    let count = count(store, named);
    if all_made(store, named) && named.methods.count() == count {
        return Cow::Borrowed(named.methods.of(&store.types.pools().objs));
    }
    let methods = (0..count).map(|index| method(cx, named, index, Need::Methods(typ)));
    Cow::Owned(methods.collect::<Option<_>>().unwrap_or_default())
}

/// The method of the instance `typ` that `is_it` takes, and its index,
/// as Go's `lookupMethod`: Go looks through the methods of the type that
/// the instance was made from and then asks the instance for the one.
#[inline(never)]
pub fn search<F: Fn(ObjId) -> bool>(
    cx: &Compare<'_>,
    (typ, named): (TypeId, Named),
    is_it: F,
) -> Option<(u32, ObjId)> {
    let store = cx.store();
    let (_, orig) = origin(store, named)?;
    for (index, at) in (0..).zip(0..orig.methods.len()) {
        let Slot::Made(declared) = slot(store, orig, at) else {
            // A method that an instance has not made is nil in the
            // list that Go reads.
            cx.fail();
            return None;
        };
        if is_it(declared) {
            let made = method(cx, named, index, Need::Method(typ, index))?;
            return Some((index, made));
        }
    }
    None
}

/// How many methods the defined type `typ` has, as Go's
/// `Named.NumMethods`.
#[must_use]
pub fn num_methods(store: &Store, typ: TypeId) -> usize {
    let named = store.types.defined(typ);
    named.map_or(0, |named| declared(store, named).len())
}

/// The method `index` of the defined type `typ`, as Go's `Named.Method`:
/// an instance makes it here when it has not yet. `None` where Go
/// panics.
pub fn expand_method(store: &mut Store, typ: TypeId, index: u32) -> Option<ObjId> {
    let at = usize::try_from(index).ok()?;
    let Type::Named(node) = store.types.get(typ) else {
        return None;
    };
    let named = store.types.named(node)?;
    if named.inst.is_none() {
        return named.methods.of(&store.types.pools().objs).get(at).copied();
    }
    // Go unpacks an instance before it looks at its methods.
    let unpacked = unpack(store, typ);
    let (instance, orig) = origin(store, named)?;
    let mut named = named;
    if named.methods.len() != orig.methods.len() && !all_made(store, named) {
        // Go asserts that an instance has made no method yet when what
        // it was made from has another number of them.
        let places = if named.methods.is_empty() {
            vec![named.obj; orig.methods.len()]
        } else {
            orig.methods.of(&store.types.pools().objs).to_vec()
        };
        named.methods = append(&mut store.types.pools_mut().objs, &places);
        store.types.named_mut(node)?.methods = named.methods;
    }
    match slot(store, named, at) {
        Slot::Made(method) => return Some(method),
        Slot::Failed => return None,
        Slot::NotYet => {}
    }
    if unpacked && undeclared(store, instance, at) {
        return None;
    }
    let made = unpacked.then(|| make(store, typ, instance, index));
    let made = made.flatten();
    if made.is_none() && store.instances.checking() {
        // The checker that is at work does not come back in Go.
        store.types.stick();
    }
    // What it is made from marks a method that cannot be made.
    let from = store.types.defined(instance.orig)?.methods;
    let mark = from.of(&store.types.pools().objs).get(at).copied()?;
    let places = named.methods.of_mut(&mut store.types.pools_mut().objs);
    *places.get_mut(at)? = made.unwrap_or(mark);
    made
}

/// Whether the method at the place `at` of the generic type of
/// `instance` has no type yet while the checker that made the instance
/// is at work, and notes that the instance waits for it. Go's
/// `expandMethod` checks the declaration of that method first; the
/// checker here does it when the question comes back, and asks again.
/// Without a checker Go panics on a method that has no type.
fn undeclared(store: &mut Store, instance: Instance, at: usize) -> bool {
    if !instance.live {
        return false;
    }
    let methods = store.types.defined(instance.orig).map(|orig| orig.methods);
    let method = methods.and_then(|methods| methods.of(&store.types.pools().objs).get(at).copied());
    let Some(method) = method else {
        return false;
    };
    let typed = store
        .objects
        .get(method)
        .is_some_and(|object| object.typ.is_some());
    if !typed {
        store.instances.wait_for(method);
    }
    !typed
}

/// Whether the instance `named` has made each method it has a place
/// for, and has one: Go then reads its list without a look at the type
/// it was made from.
fn all_made(store: &Store, named: Named) -> bool {
    let made = |at| matches!(slot(store, named, at), Slot::Made(_));
    !named.methods.is_empty() && (0..named.methods.len()).all(made)
}

/// Makes each method of the instance `typ` that can be made, as Go's
/// method set asks for them. No checker asks for a method set, so no
/// method waits for its declaration here.
pub fn expand_methods(store: &mut Store, typ: TypeId) {
    let count = u32::try_from(num_methods(store, typ)).unwrap_or(u32::MAX);
    for index in 0..count {
        expand_method(store, typ, index);
    }
}

/// Go's `expandMethod`: the method `index` of the type that the
/// instance `typ` was made from, with the type arguments in place of
/// the type parameters of its receiver, and with `typ` or a pointer to
/// it for a receiver.
///
/// The type arguments are put in only when they are as many as the type
/// parameters of the receiver. `None` where Go panics.
fn make(store: &mut Store, typ: TypeId, instance: Instance, index: u32) -> Option<ObjId> {
    let declared = expand_method(store, instance.orig, index)?;
    let object = store.objects.get(declared).copied()?;
    let old = object.typ?;
    let Type::Signature(at) = store.types.get(old) else {
        return None;
    };
    let signature = store.types.signature(at);
    let old_recv = signature.recv?;
    let pool = &store.types.pools().types;
    let rparams = signature.rparams.of(pool).to_vec();
    let targs = instance.targs.of(pool).to_vec();
    let mut new = old;
    if rparams.len() == targs.len() {
        let ctxt = instance_of(store, typ)?.ctxt?;
        let mut subst = Subst::new(store, (&rparams, &targs), Some(typ), ctxt);
        new = subst.typ(old);
        if subst.broken() {
            return None;
        }
    }
    let recv_type = if has_ptr_recv(store, &object) {
        store.types.push(Type::Pointer(typ))
    } else {
        typ
    };
    let recv = store.objects.get(old_recv).copied()?;
    let recv = copy_of(store, (old_recv, recv), recv_type);
    let Type::Signature(at) = store.types.get(new) else {
        return None;
    };
    let plain = Signature {
        recv: Some(recv),
        rparams: List::EMPTY,
        ..store.types.signature(at)
    };
    // A function type that nothing was put into is copied, so that the
    // receiver of the declared method stays.
    let new = if new == old {
        store.types.push_signature(plain)
    } else {
        *store.types.signature_mut(at)? = plain;
        new
    };
    Some(copy_of(store, (declared, object), new))
}
