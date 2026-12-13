//! Declarations that lead back to themselves: Go's `cycles.go` and
//! `validtype.go`, and `validCycle` and `cycleError` of `decl.go`.

use gosyntax::ast::Pos;
use gotypes::{
    Basic, ObjId, ObjKind, Store, Type, TypeId, instance_of, is_alias, is_generic, resolve_alias,
    set_rhs, unalias,
};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{decl_of, set_type, type_of};
use crate::declinfo::Decl;
use crate::operand::type_text;
use crate::report::{Span, error, report};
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

/// A member of a cycle: the object of a declaration, or an instance,
/// for which Go makes a type name of its own where it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    /// What a declaration declares.
    Decl(ObjId),
    /// An instance of a generic type.
    Instance(TypeId),
}

impl Member {
    /// The member that the defined type `typ` is.
    pub fn of(check: &Checker<'_>, typ: TypeId) -> Option<Self> {
        if instance_of(check.store, typ).is_some() {
            return Some(Self::Instance(typ));
        }
        declaration(check, typ).map(|(obj, _)| Self::Decl(obj))
    }

    /// Where Go's object of the member is.
    fn pos(self, check: &Checker<'_>) -> Pos {
        match self {
            Self::Decl(obj) => check.store.objects.get(obj).map(|object| object.pos),
            Self::Instance(typ) => instance_of(check.store, typ).map(|instance| instance.pos),
        }
        .unwrap_or(Pos::NONE)
    }

    /// Where the member is and what a report calls it: an instance
    /// has its type arguments.
    fn link(self, check: &Checker<'_>) -> Link {
        let name = match self {
            Self::Decl(obj) => named(check, obj),
            Self::Instance(typ) => type_text(check, typ),
        };
        (Span::at(self.pos(check)), name)
    }
}

/// The objects of the declarations `decls`.
fn objects(check: &Checker<'_>, decls: &[u32]) -> Vec<Member> {
    let objs = decls.iter().filter_map(|&at| obj_of(check, at));
    objs.map(Member::Decl).collect()
}

/// The declarations on the path from the declaration `at` on, which
/// is being checked: the cycle that reaching it again closes.
fn cycle_from(check: &Checker<'_>, at: usize) -> Vec<Member> {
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
    for &member in &cycle {
        let Member::Decl(obj) = member else {
            continue;
        };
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

/// Whether the defined type `member`, declared by the declaration
/// `decl` if this package declares it, is being checked or looked
/// into, and reports the cycle that reaching it again closes: the
/// test of the path in Go's `hasVarSize`. `steps` are the types that
/// are looked into, which Go has on the path after the declarations
/// that are being checked.
pub fn on_the_path(
    check: &mut Checker<'_>,
    (member, decl): (Member, Option<usize>),
    steps: &[Member],
) -> bool {
    let cycle = if let Some(start) = steps.iter().position(|&on| on == member) {
        steps.get(start..).unwrap_or_default().to_vec()
    } else if let Some(at) = decl.filter(|&at| check.decls.get(at).is_some_and(|decl| decl.on_path))
    {
        let mut cycle = cycle_from(check, at);
        cycle.extend(steps);
        cycle
    } else {
        return false;
    };
    cycle_error(check, &cycle, first_in_src(check, &cycle));
    true
}

/// Which member of `cycle` comes first in the source: Go's
/// `firstInSrc`.
fn first_in_src(check: &Checker<'_>, cycle: &[Member]) -> usize {
    let first = cycle.iter().enumerate();
    let first = first.min_by_key(|&(_, member)| member.pos(check));
    first.map_or(0, |(at, _)| at)
}

/// The name of `obj` in the report of a cycle: the `name` of Go's
/// `cycleError`. Go asks the object for its defined type first, and
/// an object of any kind whose type is an instance is written as
/// that instance, with its type arguments: a variable of type
/// `U[int]` is `U[int]`. An alias keeps what it stands for when it is
/// asked: the alias that a report starts with is invalid for good.
fn named(check: &Checker<'_>, obj: ObjId) -> String {
    if let Some(typ) = type_of(check, obj) {
        resolve_alias(check.store, typ);
        let typ = unalias(check.store, typ);
        let instance = matches!(check.store.types.get(typ), Type::Named(_))
            && instance_of(check.store, typ).is_some();
        if instance {
            return type_text(check, typ);
        }
    }
    check.name_of(obj).to_owned()
}

/// Reports the cycle of declarations `cycle`, starting with the
/// member at `start`: Go's `cycleError`. An alias that the report
/// starts with stands for the invalid type from then on.
///
/// One declaration alone is a type or a function: a constant or a
/// variable that refers to itself is left to the order of the values.
pub fn cycle_error(check: &mut Checker<'_>, cycle: &[Member], start: usize) {
    let Some(&first) = cycle.get(start) else {
        return;
    };
    let is_type = match first {
        Member::Decl(first) => {
            let object = check.store.objects.get(first);
            let is_type = object.is_some_and(|object| object.kind == ObjKind::TypeName);
            if is_type
                && let Some(typ) = type_of(check, first)
                && matches!(check.store.types.get(typ), Type::Alias(_))
            {
                set_rhs(check.store, typ, Basic::Invalid.id());
            }
            is_type
        }
        Member::Instance(_) => true,
    };
    let links = (0..cycle.len()).filter_map(|step| {
        let member = cycle.get((start + step) % cycle.len())?;
        Some(member.link(check))
    });
    let links: Vec<Link> = links.collect();
    report_cycle(check, is_type, &links);
}

/// A declaration of a cycle: where it is and the name that a report
/// has for it.
type Link = (Span, String);

/// Reports the cycle of the declarations `links`, of types with
/// `is_type`: the messages of Go's `cycleError`.
fn report_cycle(check: &mut Checker<'_>, is_type: bool, links: &[Link]) {
    let Some((at, name)) = links.first() else {
        return;
    };
    if links.len() == 1 {
        let msg = if is_type {
            format!("invalid recursive type: {name} refers to itself")
        } else {
            format!("invalid cycle in declaration: {name} refers to itself")
        };
        error(check, *at, Code::InvalidDeclCycle, msg);
        return;
    }
    let msg = if is_type {
        format!("invalid recursive type {name}")
    } else {
        format!("invalid cycle in declaration of {name}")
    };
    let mut parts = vec![(*at, msg)];
    let next = links.iter().cycle().skip(1);
    for ((at, name), (_, next)) in links.iter().zip(next) {
        parts.push((*at, format!("{name} refers to {next}")));
    }
    report(check, Code::InvalidDeclCycle, false, &parts);
}

/// The object that declares a type and the right-hand side of its
/// declaration, once that is read.
type Declaration = (ObjId, Option<TypeId>);

/// The declaration of the defined type or alias `typ`.
pub fn declaration(check: &Checker<'_>, typ: TypeId) -> Option<Declaration> {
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
        // An instance has a name of its own in Go, which no
        // declaration is checked for: only what it was unpacked to
        // counts.
        if instance_of(check.store, typ).is_none() {
            // A name of another package or of the universe is declared
            // to its end, and so is all that it leads to.
            let Some(at) = decl_of(check, obj) else {
                return true;
            };
            if check.decls.get(at).is_some_and(|decl| decl.on_path) {
                let cycle = cycle_from(check, at);
                cycle_error(check, &cycle, first_in_src(check, &cycle));
                return false;
            }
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
