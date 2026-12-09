//! Interfaces in unification: two interfaces with the same methods,
//! one with the methods of the other, and an interface against a type
//! that has its methods.

use std::borrow::Cow;

use crate::compare::Env;
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::identical::Pair;
use crate::ids::same_id;
use crate::inside::typ_of;
use crate::lookup::{Lookup, Wanted, member};
use crate::object::ObjKind;
use crate::terms::equal;
use crate::types::Type;
use crate::typeset::{Method, TypeSet};
use crate::unify::{Mode, Unifier};

/// The type sets of two interfaces.
type Sets<'s> = (Cow<'s, TypeSet>, Cow<'s, TypeSet>);

/// The type sets of two interfaces, if both are limited to comparable
/// types or neither is and they have the same terms.
fn sets<'s>(unifier: &mut Unifier<'s>, x: (IfaceRef, Env), y: (IfaceRef, Env)) -> Option<Sets<'s>> {
    let cx = &mut unifier.cx;
    let (first, second) = (cx.interface_set(x.0, x.1), cx.interface_set(y.0, y.1));
    let alike = first.comparable == second.comparable && equal(cx, &first.terms, &second.terms);
    alike.then_some((first, second))
}

/// Whether the types of two methods unify exactly.
fn methods(unifier: &mut Unifier<'_>, x: Method, y: Method, around: Option<&Pair<'_>>) -> bool {
    let store = unifier.cx.store();
    let (first, second) = (typ_of(store, x.obj), typ_of(store, y.obj));
    unifier.nify(first, second, Mode::Exact, around)
}

/// Two interfaces with the same methods.
pub fn exactly(
    unifier: &mut Unifier<'_>,
    x: (IfaceRef, Env),
    y: (IfaceRef, Env),
    around: Option<&Pair<'_>>,
) -> bool {
    let Some((first, second)) = sets(unifier, x, y) else {
        return false;
    };
    if first.methods.len() != second.methods.len() {
        return false;
    }
    let pair = Pair { x, y, around };
    if pair.met() {
        return true;
    }
    let store = unifier.cx.store();
    let mut pairs = first.methods.iter().zip(&second.methods);
    pairs.all(|(&f, &g)| same_id(store, f.obj, g.obj) && methods(unifier, f, g, Some(&pair)))
}

/// Two interfaces of which one has the methods of the other.
///
/// Go looks for the two among the interfaces it is inside and then
/// forgets those. It is inside none here: only two interfaces that are
/// to be the same are kept, and every type inside them is to be the
/// same too, but for the underlying type that the type set of a type
/// parameter shares, which is no interface.
pub fn loosely(unifier: &mut Unifier<'_>, x: (IfaceRef, Env), y: (IfaceRef, Env)) -> bool {
    let Some((first, second)) = sets(unifier, x, y) else {
        return false;
    };
    let (few, many) = if first.methods.len() > second.methods.len() {
        (second, first)
    } else {
        (first, second)
    };
    let store = unifier.cx.store();
    // Both lists are in the order of the ids.
    let mut rest = many.methods.iter();
    few.methods.iter().all(|&f| {
        let found = rest.find(|g| same_id(store, f.obj, g.obj));
        found.is_some_and(|&g| methods(unifier, f, g, None))
    })
}

/// An interface and a type that has its methods, with types that
/// unify exactly.
pub fn has_methods(
    unifier: &mut Unifier<'_>,
    interface: (IfaceRef, Env),
    typ: Option<TypeId>,
    around: Option<&Pair<'_>>,
) -> bool {
    let Some(typ) = typ else {
        return false;
    };
    let store = unifier.cx.store();
    let set = unifier.cx.interface_set(interface.0, interface.1);
    set.methods.iter().all(|wanted| {
        let Some(method) = store.objects.get(wanted.obj) else {
            return false;
        };
        let name = Wanted::of(store, method, false);
        let Lookup::Found { obj, .. } = member(&mut unifier.cx, typ, false, &name) else {
            return false;
        };
        method_as(unifier, method.typ, obj, around)
    })
}

/// Whether `found` is a method without type parameters of its own
/// whose type unifies exactly with `wanted`.
fn method_as(
    unifier: &mut Unifier<'_>,
    wanted: Option<TypeId>,
    found: ObjId,
    around: Option<&Pair<'_>>,
) -> bool {
    let store = unifier.cx.store();
    let Some(object) = store.objects.get(found) else {
        return false;
    };
    if !matches!(object.kind, ObjKind::Func { .. }) {
        return false;
    }
    let Some(typ) = object.typ else {
        // Go's checker declares the method here and asserts that it
        // has a type then.
        unifier.cx.fail();
        return false;
    };
    let generic = matches!(store.types.get(typ),
        Type::Signature(at) if !store.types.signature(at).tparams.is_empty());
    !generic && unifier.nify(wanted, Some(typ), Mode::Exact, around)
}
