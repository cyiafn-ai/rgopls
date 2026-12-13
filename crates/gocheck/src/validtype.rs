//! Types that would hold a value of themselves: Go's `validtype.go`.

use gotypes::{Basic, Type, TypeId, instance_of, set_rhs, type_params, unalias, unpack};

use crate::ask::identical;
use crate::built::Unchecked;
use crate::checker::Checker;
use crate::cycles::{Member, cycle_error, declaration};
use crate::decl::type_of;
use crate::deep::nested;

/// The defined types that a walk is inside of. A checker keeps the
/// two lists from one walk to the next, so that a walk allocates
/// nothing.
#[derive(Debug, Default)]
pub struct Walk {
    /// The types whose values hold the type that is looked at: Go's
    /// `nest`. A type argument is looked at from where its instance
    /// was written, without the types from the instance on.
    nest: Vec<TypeId>,
    /// Every defined type on the way down, for the report: Go's
    /// `path`.
    path: Vec<TypeId>,
}

/// Reports the type that the object `obj` declares if a value of it
/// would hold a value of itself: Go's `validType`.
pub fn valid_type(check: &mut Checker<'_>, obj: gotypes::ObjId) {
    let Some(typ) = type_of(check, obj) else {
        return;
    };
    // An alias of a defined type or of an instance has it looked at
    // once more: Go's `asNamed`. That finds what the walk for the
    // type itself never came to, because it ended at the first type
    // that holds itself.
    let typ = unalias(check.store, typ);
    if matches!(check.store.types.get(typ), Type::Named(_)) {
        let mut walk = std::mem::take(&mut check.walk);
        holds_no(check, typ, &mut walk);
        // Every type that the walk put on a list it took off again.
        check.walk = walk;
    }
}

/// The place among `types` of the first type that is identical to
/// the defined type `typ`. One that is no `instance` is identical to
/// itself alone.
fn found(check: &mut Checker<'_>, types: &[TypeId], typ: TypeId, instance: bool) -> Option<usize> {
    types
        .iter()
        .position(|&within| within == typ || (instance && identical(check.store, within, typ)))
}

/// Whether a value of the type `typ` holds no value of a type of
/// the nest of `walk`: Go's `validType0`. The first type of the nest
/// that is met again is reported, and the type it was declared as,
/// or made from, is invalid from then on.
fn holds_no(check: &mut Checker<'_>, mut typ: TypeId, walk: &mut Walk) -> bool {
    loop {
        typ = unalias(check.store, typ);
        let node = check.store.types.get(typ);
        if let Type::Array(array) = node {
            typ = array.elem;
            continue;
        }
        if matches!(node, Type::Struct(_) | Type::Interface(_) | Type::Union(_)) {
            return parts_hold_no(check, node, walk);
        }
        if matches!(node, Type::TypeParam(_)) {
            return argument_holds_no(check, typ, walk);
        }
        if !matches!(node, Type::Named(_)) {
            return true;
        }
        let instance = instance_of(check.store, typ);
        let orig = instance.map_or(typ, |instance| instance.orig);
        let instance = instance.is_some();
        if found(check, &walk.nest, typ, instance).is_some() {
            set_rhs(check.store, orig, Basic::Invalid.id());
            check.store.recursive = true;
            let start = found(check, &walk.path, typ, instance).unwrap_or_default();
            let cycle = walk.path.get(start..).unwrap_or_default();
            let cycle = cycle.iter().filter_map(|&typ| Member::of(check, typ));
            let cycle: Vec<Member> = cycle.collect();
            cycle_error(check, &cycle, 0);
            return false;
        }
        let rhs = declaration(check, orig).and_then(|(_, rhs)| rhs);
        // Most types are defined as a type that holds no values of
        // another, and need no place in the nest.
        let Some(rhs) = rhs.filter(|&rhs| holds_values(check, rhs)) else {
            return true;
        };
        walk.nest.push(typ);
        walk.path.push(typ);
        let valid = inside(check, rhs, walk);
        walk.path.pop();
        walk.nest.pop();
        return valid;
    }
}

/// [`holds_no`] for the type parameter `param`: the type argument
/// that the innermost type of the nest has for it is looked at, in
/// the nest in which that instance was written.
fn argument_holds_no(check: &mut Checker<'_>, param: TypeId, walk: &mut Walk) -> bool {
    let Some(inst) = walk.nest.pop() else {
        return true;
    };
    // Go asks the instance for its type parameters, which unpacks it.
    unpack(check.store, inst);
    let store = &*check.store;
    let params = type_params(store, inst);
    let params = params.of(&store.types.pools().types);
    let at = params.iter().position(|&other| other == param);
    let targs = instance_of(store, inst).map(|instance| instance.targs);
    let targ = targs.zip(at).and_then(|(targs, at)| {
        let targs = targs.of(&store.types.pools().types);
        targs.get(at).copied()
    });
    let valid = targ.is_none_or(|targ| inside(check, targ, walk));
    walk.nest.push(inst);
    valid
}

/// The type at the place `at` among the fields of a struct type, the
/// embedded types of an interface type or the terms of a union, each
/// of which is `node`. `None` is the end, and a field without a type
/// has the invalid type.
fn part(check: &Checker<'_>, node: Type, at: usize) -> Option<TypeId> {
    let types = &check.store.types;
    let pools = types.pools();
    match node {
        Type::Struct(written) => {
            let field = written.fields.of(&pools.objs).get(at)?;
            Some(type_of(check, *field).unwrap_or(Basic::Invalid.id()))
        }
        Type::Interface(interface) => {
            let embeddeds = types.interface(interface).embeddeds;
            embeddeds.of(&pools.types).get(at).copied()
        }
        Type::Union(terms) => Some(terms.of(&pools.terms).get(at)?.typ),
        Type::Basic(_)
        | Type::Array(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Tuple(_)
        | Type::Signature(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Named(_)
        | Type::TypeParam(_)
        | Type::Alias(_) => None,
    }
}

/// [`holds_no`] for each field of a struct type, each embedded type
/// of an interface type or each term of a union, which `node` is.
/// They are read one at a time, so that no list of them is made for
/// the way down.
fn parts_hold_no(check: &mut Checker<'_>, node: Type, walk: &mut Walk) -> bool {
    let mut at = 0;
    while let Some(typ) = part(check, node, at) {
        if !inside(check, typ, walk) {
            return false;
        }
        at += 1;
    }
    true
}

/// Whether a value of the type `typ` may hold values of other types:
/// what [`holds_no`] looks into.
fn holds_values(check: &Checker<'_>, typ: TypeId) -> bool {
    let node = check.store.types.get(unalias(check.store, typ));
    match node {
        Type::Array(_) | Type::Struct(_) | Type::Named(_) | Type::Union(_) | Type::TypeParam(_) => {
            true
        }
        Type::Interface(interface) => !check.store.types.interface(interface).embeddeds.is_empty(),
        Type::Basic(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Tuple(_)
        | Type::Signature(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Alias(_) => false,
    }
}

/// [`holds_no`] one level further down. Once the package is too deep
/// to check, no level is walked any more: through aliases that hold
/// each other the walk would otherwise go down again from every level
/// on its way up, which never ends in time.
fn inside(check: &mut Checker<'_>, typ: TypeId, walk: &mut Walk) -> bool {
    let mut valid = true;
    if check.unchecked == Some(Unchecked::Deep) {
        return valid;
    }
    nested(check, |check| valid = holds_no(check, typ, walk));
    valid
}
