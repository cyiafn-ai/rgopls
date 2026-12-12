//! Declarations that lead back to themselves: Go's `cycles.go` and
//! `validtype.go`, and `validCycle` and `cycleError` of `decl.go`.

use gotypes::{
    Basic, ObjId, ObjKind, Store, Type, TypeId, is_alias, is_generic, resolve_alias, set_rhs,
    unalias,
};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{decl_of, set_type, type_of};
use crate::declinfo::Decl;
use crate::deep::nested;
use crate::report::{at_obj, error, report};
use crate::resolve::ident_text;

/// What `direct_cycle` knows of a declaration it has not met.
const WHITE: u32 = 0;
/// What it knows of one whose names it has followed to their end.
const BLACK: u32 = u32::MAX;

/// Finds the types whose declarations name each other in a ring
/// without any type between the names, and reports them: Go's
/// `directCycles`.
pub fn direct_cycles(check: &mut Checker<'_>) {
    if check.type_decls.is_empty() {
        return;
    }
    let mut seen = vec![WHITE; check.decls.len()];
    for at in check.type_decls.clone() {
        direct_cycle(check, at, &mut seen);
    }
}

/// The declaration of the type that the declaration `at` names as its
/// whole right-hand side, if the package scope declares that name as a
/// type.
fn named_by(check: &mut Checker<'_>, at: u32) -> Option<u32> {
    let decl = check.decls.get(usize::try_from(at).ok()?)?;
    let (file, rhs) = (decl.file, decl.typ?);
    let Built::Ident(id) = kind(rhs) else {
        return None;
    };
    check.enter(file);
    let name = check.store.names.find(ident_text(check, id))?;
    let obj = check.store.scopes.lookup(check.scope, name)?;
    let next = decl_of(check, obj)?;
    let is_type = check.decls.get(next).is_some_and(Decl::is_type);
    u32::try_from(next).ok().filter(|_| is_type)
}

/// Follows the names from the declaration `at`: Go's `directCycle`.
/// `seen` has for each declaration whether it was followed before,
/// or its place on the way plus one while it is followed.
fn direct_cycle(check: &mut Checker<'_>, mut at: u32, seen: &mut [u32]) {
    let mut path: Vec<u32> = Vec::new();
    while let Some(state) = seen.get_mut(place(at)) {
        if *state == BLACK {
            break;
        }
        if let Some(start) = state.checked_sub(1) {
            if let Some(obj) = obj_of(check, at) {
                set_type(check, obj, Basic::Invalid.id());
            }
            let cycle = objects(check, path.get(place(start)..).unwrap_or_default());
            cycle_error(check, &cycle, first_in_src(check, &cycle));
            break;
        }
        path.push(at);
        *state = u32::try_from(path.len()).unwrap_or(BLACK);
        let Some(next) = named_by(check, at) else {
            break;
        };
        at = next;
    }
    for at in path {
        if let Some(state) = seen.get_mut(place(at)) {
            *state = BLACK;
        }
    }
}

/// A number of a declaration as an index.
fn place(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

/// The object that the declaration `at` declares.
fn obj_of(check: &Checker<'_>, at: u32) -> Option<ObjId> {
    check.decls.get(place(at)).map(|decl| decl.obj)
}

/// The objects of the declarations `decls`.
fn objects(check: &Checker<'_>, decls: &[u32]) -> Vec<ObjId> {
    let objs = decls.iter().filter_map(|&at| obj_of(check, at));
    objs.collect()
}

/// The declarations on the path from the declaration `at` on, which
/// is being checked: the cycle that reaching it again closes.
fn cycle_from(check: &Checker<'_>, at: usize) -> Vec<ObjId> {
    let start = check.path.iter().rposition(|&on| place(on) == at);
    let cycle = start.and_then(|start| check.path.get(start..));
    objects(check, cycle.unwrap_or_default())
}

/// Whether the cycle that reaching the declaration `at` again closes
/// is allowed, and reports one that is not: Go's `validCycle`.
///
/// A cycle of constants and variables alone is reported with the
/// order of the values. A cycle of types, and functions, needs a type
/// definition, or the aliases would never end. A function counts as
/// neither.
pub fn valid_cycle(check: &mut Checker<'_>, at: usize) -> bool {
    let cycle = cycle_from(check, at);
    let (mut values, mut defined) = (0, 0);
    for &obj in &cycle {
        match check.store.objects.get(obj).map(|object| object.kind) {
            Some(ObjKind::TypeName) => {
                // A generic type that the constraints of a type
                // parameter list reach again is no cycle.
                let typ = type_of(check, obj).filter(|_| check.env.in_tparam_list.is_some());
                if typ.is_some_and(|typ| is_generic(check.store, typ)) {
                    return true;
                }
                defined += usize::from(!is_alias(check.store, obj));
            }
            Some(ObjKind::Const(_) | ObjKind::Var { .. }) => values += 1,
            Some(
                ObjKind::Func { .. }
                | ObjKind::PkgName { .. }
                | ObjKind::Label { .. }
                | ObjKind::Builtin(_)
                | ObjKind::Nil,
            )
            | None => {}
        }
    }
    if values == cycle.len() || (values == 0 && defined > 0) {
        return true;
    }
    cycle_error(check, &cycle, first_in_src(check, &cycle));
    false
}

/// Whether the defined type that `obj` declares, by the declaration
/// `decl` if this package declares it, is being checked or looked
/// into, and reports the cycle that reaching it again closes: the
/// test of the path in Go's `hasVarSize`. `foreign` are the types of
/// other packages that are looked into, which Go has on the path too.
pub fn on_the_path(
    check: &mut Checker<'_>,
    (obj, decl): (ObjId, Option<usize>),
    foreign: &[ObjId],
) -> bool {
    let cycle = if let Some(at) = decl {
        if !check.decls.get(at).is_some_and(|decl| decl.on_path) {
            return false;
        }
        cycle_from(check, at)
    } else {
        let start = foreign.iter().position(|&on| on == obj);
        let Some(cycle) = start.and_then(|start| foreign.get(start..)) else {
            return false;
        };
        cycle.to_vec()
    };
    cycle_error(check, &cycle, first_in_src(check, &cycle));
    true
}

/// Which object of `cycle` comes first in the source: Go's
/// `firstInSrc`.
fn first_in_src(check: &Checker<'_>, cycle: &[ObjId]) -> usize {
    let pos = |&obj: &ObjId| check.store.objects.get(obj).map(|object| object.pos);
    let first = cycle.iter().enumerate().min_by_key(|&(_, obj)| pos(obj));
    first.map_or(0, |(at, _)| at)
}

/// The name of `obj` in the report of a cycle: the `name` of Go's
/// `cycleError`. Go asks the object for its defined type first, to
/// write an instance with its type arguments. No instance is built,
/// but the question stays: an alias keeps what it stands for when it
/// is asked, so the alias that a report starts with is invalid for
/// good.
fn named<'c>(check: &'c Checker<'_>, obj: ObjId) -> &'c str {
    if let Some(typ) = type_of(check, obj) {
        resolve_alias(check.store, typ);
    }
    check.name_of(obj)
}

/// Reports the cycle of declarations `cycle`, starting with the object
/// at `start`: Go's `cycleError`. An alias that the report starts with
/// stands for the invalid type from then on.
///
/// One declaration alone is a type or a function: a constant or a
/// variable that refers to itself is left to the order of the values.
fn cycle_error(check: &mut Checker<'_>, cycle: &[ObjId], start: usize) {
    let Some(&first) = cycle.get(start) else {
        return;
    };
    let object = check.store.objects.get(first);
    let is_type = object.is_some_and(|object| object.kind == ObjKind::TypeName);
    if is_type
        && let Some(typ) = type_of(check, first)
        && matches!(check.store.types.get(typ), Type::Alias(_))
    {
        set_rhs(check.store, typ, Basic::Invalid.id());
    }
    let name = named(check, first);
    if cycle.len() == 1 {
        let msg = if is_type {
            format!("invalid recursive type: {name} refers to itself")
        } else {
            format!("invalid cycle in declaration: {name} refers to itself")
        };
        error(check, at_obj(check, first), Code::InvalidDeclCycle, msg);
        return;
    }
    let msg = if is_type {
        format!("invalid recursive type {name}")
    } else {
        format!("invalid cycle in declaration of {name}")
    };
    let mut parts = vec![(at_obj(check, first), msg)];
    let mut obj = first;
    for step in 1..=cycle.len() {
        let Some(&next) = cycle.get((start + step) % cycle.len()) else {
            break;
        };
        let msg = format!("{} refers to {}", named(check, obj), named(check, next));
        parts.push((at_obj(check, obj), msg));
        obj = next;
    }
    report(check, Code::InvalidDeclCycle, false, &parts);
}

/// The object that declares a type and the right-hand side of its
/// declaration, once that is read.
type Declaration = (ObjId, Option<TypeId>);

/// The declaration of the defined type or alias `typ`.
fn declaration(check: &Checker<'_>, typ: TypeId) -> Option<Declaration> {
    let types = &check.store.types;
    let node = types.get(typ);
    if let Type::Named(at) = node {
        types.named(at).map(|named| (named.obj, named.rhs))
    } else if let Type::Alias(at) = node {
        types.alias(at).map(|alias| (alias.obj, alias.rhs))
    } else {
        None
    }
}

/// The right-hand side of the declaration of the defined type or
/// alias `typ`, once it is read: Go's `fromRHS`.
pub fn rhs_of(store: &Store, typ: TypeId) -> Option<TypeId> {
    let node = store.types.get(typ);
    if let Type::Named(at) = node {
        store.types.named(at)?.rhs
    } else if let Type::Alias(at) = node {
        store.types.alias(at)?.rhs
    } else {
        None
    }
}

/// Whether the type `typ` has an underlying type already, and reports
/// the cycle if it is still being declared: Go's `isComplete`.
///
/// Names that lead back to themselves without a declaration that is
/// being checked are passed as complete. Go never ends on them.
pub fn is_complete(check: &mut Checker<'_>, typ: TypeId) -> bool {
    // Only a name can be declared still, and most types asked about
    // are none.
    let name = matches!(check.store.types.get(typ), Type::Named(_) | Type::Alias(_));
    !name || is_declared(check, typ)
}

/// [`is_complete`] for a defined type or an alias.
#[inline(never)]
fn is_declared(check: &mut Checker<'_>, mut typ: TypeId) -> bool {
    for _ in 0..=check.decls.len() {
        let Some((obj, rhs)) = declaration(check, typ) else {
            return true;
        };
        // A name of another package or of the universe is declared to
        // its end, and so is all that it leads to.
        let Some(at) = decl_of(check, obj) else {
            return true;
        };
        if check.decls.get(at).is_some_and(|decl| decl.on_path) {
            let cycle = cycle_from(check, at);
            cycle_error(check, &cycle, first_in_src(check, &cycle));
            return false;
        }
        let Some(rhs) = rhs else {
            return true;
        };
        typ = rhs;
    }
    // A name met twice: Go walks the ring until its stack overflows.
    check.decline(Unchecked::Deep);
    false
}

/// Reports the type that the object `obj` declares if a value of it
/// would hold a value of itself: Go's `validType`.
pub fn valid_type(check: &mut Checker<'_>, obj: ObjId) {
    let Some(typ) = type_of(check, obj) else {
        return;
    };
    let typ = unalias(check.store, typ);
    if matches!(check.store.types.get(typ), Type::Named(_)) {
        holds_no(check, typ, &mut Vec::new());
    }
}

/// Whether a value of the type `typ` holds no value of a type of
/// `nest`, the defined types that are being looked into: Go's
/// `validType0`. The first type of `nest` that is met again is
/// reported, and is invalid from then on.
///
/// Without type parameters the types looked into are Go's `nest` and
/// `path` at once.
fn holds_no(check: &mut Checker<'_>, mut typ: TypeId, nest: &mut Vec<TypeId>) -> bool {
    loop {
        typ = unalias(check.store, typ);
        let node = check.store.types.get(typ);
        if let Type::Array(array) = node {
            typ = array.elem;
            continue;
        }
        if matches!(node, Type::Struct(_) | Type::Interface(_) | Type::Union(_)) {
            return parts_hold_no(check, node, nest);
        }
        let Type::Named(at) = node else {
            return true;
        };
        if let Some(start) = nest.iter().position(|&within| within == typ) {
            set_rhs(check.store, typ, Basic::Invalid.id());
            check.store.recursive = true;
            let cycle = nest.get(start..).unwrap_or_default();
            let objs = cycle.iter().filter_map(|&typ| declaration(check, typ));
            let objs: Vec<ObjId> = objs.map(|(obj, _)| obj).collect();
            cycle_error(check, &objs, 0);
            return false;
        }
        let rhs = check.store.types.named(at).and_then(|named| named.rhs);
        // Most types are defined as a type that holds no values of
        // another, and need no place in `nest`.
        let Some(rhs) = rhs.filter(|&rhs| holds_values(check, rhs)) else {
            return true;
        };
        nest.push(typ);
        let valid = inside(check, rhs, nest);
        nest.pop();
        return valid;
    }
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
fn parts_hold_no(check: &mut Checker<'_>, node: Type, nest: &mut Vec<TypeId>) -> bool {
    let mut at = 0;
    while let Some(typ) = part(check, node, at) {
        if !inside(check, typ, nest) {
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
        Type::Array(_) | Type::Struct(_) | Type::Named(_) | Type::Union(_) => true,
        Type::Interface(interface) => !check.store.types.interface(interface).embeddeds.is_empty(),
        Type::Basic(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Tuple(_)
        | Type::Signature(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::TypeParam(_)
        | Type::Alias(_) => false,
    }
}

/// [`holds_no`] one level further down. Once the package is too deep
/// to check, no level is walked any more: through aliases that hold
/// each other the walk would otherwise go down again from every level
/// on its way up, which never ends in time.
fn inside(check: &mut Checker<'_>, typ: TypeId, nest: &mut Vec<TypeId>) -> bool {
    let mut valid = true;
    if check.unchecked == Some(Unchecked::Deep) {
        return valid;
    }
    nested(check, |check| valid = holds_no(check, typ, nest));
    valid
}
