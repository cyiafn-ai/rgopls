//! Whether a type implements an interface or satisfies a constraint,
//! and whether a value of an interface can be asserted to have a type:
//! Go's `Checker.implements`, `Implements`, `Satisfies`, `AssertableTo`
//! and `Checker.assertableTo`.

use crate::basic::Basic;
use crate::compare::{Compare, In};
use crate::id::TypeId;
use crate::identical::same;
use crate::missing::{Judge, Missing, missing, pointer_has};
use crate::nesting::Nesting;
use crate::predicates::{comparable_type, set_comparable};
use crate::store::Store;
use crate::terms::{Terms, Typed, subset};
use crate::types::{Struct, Type};
use crate::typeset::TypeSet;

/// Why a type does not implement an interface or satisfy a constraint.
/// [`crate::unmet_cause`] is the text of Go's error for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmet {
    /// What is to be implemented is no interface.
    NotInterface,
    /// No type is in the type set of the interface.
    EmptySet,
    /// The type lacks a method.
    Method(Missing),
    /// The type is an interface, and not all of its types are in the
    /// type set.
    NotSubset,
    /// The type is not in the type set. `tilde` is the type of the
    /// first term that would take it with a tilde.
    NotInSet {
        /// The type of that term.
        tilde: Option<TypeId>,
    },
    /// The type is not comparable and the interface asks for that.
    NotComparable,
    /// The type is comparable only as the specification has it from
    /// Go 1.20, an interface or a type with one inside, and the file
    /// that a checker reads is older.
    Later,
}

/// How a type is asked to implement an interface.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// As a type argument for a constraint: an interface then
    /// satisfies `comparable`.
    pub constraint: bool,
    /// By a checker in a file before go1.20, where it does not.
    pub early: bool,
}

impl Rule {
    /// The rule for a type that implements, or with `constraint`
    /// satisfies, without a checker.
    #[must_use]
    pub const fn of(constraint: bool) -> Self {
        Self {
            constraint,
            early: false,
        }
    }

    /// The rule for a type argument, in a file before go1.20 if
    /// `early`.
    #[must_use]
    pub const fn constraint(early: bool) -> Self {
        Self {
            constraint: true,
            early,
        }
    }
}

/// Whether a type is the invalid type. None, Go's nil, is not.
fn invalid(under: Option<In>) -> bool {
    under.is_some_and(|under| under.typ == Basic::Invalid.id())
}

/// The struct that `typ` or what it points to has under it, as Go's
/// `derefStructPtr` finds it, with the type that it is.
fn struct_behind(cx: &Compare<'_>, typ: TypeId) -> Option<(TypeId, Struct)> {
    let types = &cx.store().types;
    let under = cx.under(In::plain(typ))?;
    let behind = if let Type::Pointer(base) = types.get(under.typ) {
        cx.under(In::plain(base))?
    } else {
        under
    };
    if let Type::Struct(strukt) = types.get(behind.typ) {
        Some((behind.typ, strukt))
    } else {
        None
    }
}

/// Whether `typ` is a struct, or points to one, that embeds the invalid
/// type at any depth, as Go's `hasInvalidEmbeddedFields`: such a type
/// may have any method.
fn embeds_invalid(cx: &Compare<'_>, typ: TypeId, seen: &mut Nesting) -> bool {
    let store = cx.store();
    let Some((behind, strukt)) = struct_behind(cx, typ) else {
        return false;
    };
    if !seen.insert(behind) {
        return false;
    }
    let fields = strukt.fields.of(&store.types.pools().objs);
    let mut embedded = fields.iter().filter_map(|&field| {
        let field = store.objects.get(field)?;
        if field.is_embedded() && field.typ.is_none() {
            // Go asks the type of the field for its underlying type.
            cx.fail();
        }
        field.typ.filter(|_| field.is_embedded())
    });
    embedded.any(|typ| !cx.is_valid(In::plain(typ)) || embeds_invalid(cx, typ, seen))
}

/// The method of the interface `t` that `v` lacks, as Go's
/// `hasAllMethods` has it: none for a type that embeds the invalid
/// type.
///
/// An interface `v` lacks a method that it does not have. Go can also
/// ask this as of a value in an interface, which may have any method,
/// and only does where `v` is no interface. `judge` says whether a
/// method that `v` has is the one that `t` asks for.
pub fn lacking<'s, J: Judge<'s>>(judge: &mut J, v: TypeId, t: TypeId) -> Option<Missing> {
    if !judge.cx().is_valid(In::plain(v)) {
        return None;
    }
    let lacking = missing(judge, v, t, true)?;
    (!embeds_invalid(judge.cx(), v, &mut Nesting::default())).then_some(lacking)
}

/// Whether the type `v`, read as `under`, is one of `term`, as Go's
/// `term.includes`.
fn includes(cx: &mut Compare<'_>, term: Typed, (v, under): (TypeId, Option<In>)) -> bool {
    let typ = if term.tilde {
        under
    } else {
        Some(In::plain(v))
    };
    same(cx, Some(term.at), typ)
}

/// Why the type `v`, which is no interface, is in none of `terms`, and
/// none if it is in one.
fn outside(cx: &mut Compare<'_>, terms: &Terms, v: (TypeId, Option<In>)) -> Option<Unmet> {
    let mut tilde = None;
    for &term in terms.terms() {
        if includes(cx, term, v) {
            return None;
        }
        // A term of a type that is its own underlying type may only
        // lack the tilde.
        let own = cx.under(term.at);
        if tilde.is_none() && !term.tilde && same(cx, Some(term.at), own) {
            let wider = Typed {
                tilde: true,
                at: term.at,
            };
            tilde = includes(cx, wider, v).then_some(term.at.typ);
        }
    }
    Some(Unmet::NotInSet { tilde })
}

/// Whether `v` is comparable as the interface with the type set `set`
/// asks it to be. As a constraint an interface is, whatever its type
/// set, as the specification has it from Go 1.20.
fn comparable_as(cx: &mut Compare<'_>, set: &TypeSet, v: TypeId, rule: Rule) -> Option<Unmet> {
    if !set_comparable(cx, set, &mut Nesting::default()) {
        return None;
    }
    let v = In::plain(v);
    if comparable_type(cx, v, false, &mut Nesting::default()) {
        return None;
    }
    if rule.constraint && comparable_type(cx, v, true, &mut Nesting::default()) {
        return rule.early.then_some(Unmet::Later);
    }
    Some(Unmet::NotComparable)
}

/// Why `v` does not implement `t`, or as a `constraint` does not
/// satisfy it, and none if it does: Go's `Checker.implements`.
pub fn check(cx: &mut Compare<'_>, v: TypeId, t: TypeId, rule: Rule) -> Option<Unmet> {
    let store = cx.store();
    let (under_v, under_t) = (cx.under(In::plain(v)), cx.under(In::plain(t)));
    // Something invalid was reported where it was made.
    if invalid(under_v) || invalid(under_t) {
        return None;
    }
    let node = |under: Option<In>| under.map(|under| store.types.get(under.typ));
    if let Some(Type::Pointer(base)) = node(under_v)
        && invalid(cx.under(In::plain(base)))
    {
        return None;
    }
    let (Some(Type::Interface(at)), Some(under_t)) = (node(under_t), under_t) else {
        return Some(Unmet::NotInterface);
    };
    let set = cx.interface_set(at, under_t.env);
    if set.is_all() {
        return None;
    }
    // An interface without types implements every interface.
    let own = cx.interface(In::plain(v));
    let own = own.map(|(own, env)| cx.interface_set(own, env));
    if own.as_ref().is_some_and(|own| own.is_empty()) {
        return None;
    }
    if set.is_empty() {
        return Some(Unmet::EmptySet);
    }
    if let Some(lacking) = lacking(cx, v, t) {
        return Some(Unmet::Method(lacking));
    }
    let limited = !set.terms.is_all();
    let unmet = match own {
        Some(own) if limited && !subset(cx, &own.terms, &set.terms) => Some(Unmet::NotSubset),
        None if limited => outside(cx, &set.terms, (v, under_v)),
        Some(_) | None => None,
    };
    unmet.or_else(|| comparable_as(cx, &set, v, rule))
}

/// The interface under `t` and whether it is one that every type
/// implements, as Go's `Interface.Empty`.
fn every(cx: &mut Compare<'_>, t: TypeId) -> bool {
    let interface = cx.interface(In::plain(t));
    interface.is_some_and(|(at, env)| cx.interface_set(at, env).is_all())
}

/// Go's `Implements`, and with `constraint` Go's `Satisfies`, for a
/// question that is being asked.
pub fn holds(cx: &mut Compare<'_>, v: TypeId, t: TypeId, constraint: bool) -> bool {
    if !constraint {
        if every(cx, t) {
            return true;
        }
        if invalid(cx.under(In::plain(v))) {
            return false;
        }
    }
    check(cx, v, t, Rule::of(constraint)).is_none()
}

/// The method that keeps a value of the interface `v` from having the
/// type `t`, as Go's `Checker.assertableTo`: none where `t` is an
/// interface, because the value may have any method.
pub fn unassertable(cx: &mut Compare<'_>, v: TypeId, t: TypeId) -> Option<Missing> {
    if cx.interface(In::plain(t)).is_some() {
        return None;
    }
    lacking(cx, t, v)
}

/// Go's `AssertableTo`, for a question that is being asked.
pub fn asserts(cx: &mut Compare<'_>, v: TypeId, t: TypeId) -> bool {
    if invalid(cx.under(In::plain(t))) {
        return false;
    }
    cx.interface(In::plain(t)).is_some() || check(cx, t, v, Rule::of(false)).is_none()
}

/// Whether the type `v` implements the interface `t`, as Go's
/// `Implements`. `t` is an interface or has one under it.
#[must_use]
pub fn implements(store: &Store, v: TypeId, t: TypeId) -> bool {
    holds(&mut Compare::new(store), v, t, false)
}

/// Whether the type `v` satisfies the constraint `t`, as Go's
/// `Satisfies`: an interface that is not strictly comparable satisfies
/// `comparable` too.
#[must_use]
pub fn satisfies(store: &Store, v: TypeId, t: TypeId) -> bool {
    holds(&mut Compare::new(store), v, t, true)
}

/// Why the type `v` does not implement `t`, or as a `constraint` does
/// not satisfy it, and none if it does: Go's `Checker.implements`,
/// which takes the invalid type to implement anything.
#[must_use]
pub fn unmet(store: &Store, v: TypeId, t: TypeId, constraint: bool) -> Option<Unmet> {
    check(&mut Compare::new(store), v, t, Rule::of(constraint))
}

/// Whether a value of the interface `v` can be asserted to have the
/// type `t`, as Go's `AssertableTo`.
#[must_use]
pub fn assertable_to(store: &Store, v: TypeId, t: TypeId) -> bool {
    asserts(&mut Compare::new(store), v, t)
}

/// The method that keeps a value of the interface `v` from being
/// asserted to have the type `t`, as the checker asks it: Go's
/// `Checker.assertableTo`.
#[must_use]
pub fn assertion_lacks(store: &Store, v: TypeId, t: TypeId) -> Option<Missing> {
    unassertable(&mut Compare::new(store), v, t)
}

/// Whether a pointer to the type `base`, which is neither an interface
/// nor a type parameter, can be assigned to the interface `t`, as Go's
/// `AssignableTo(NewPointer(base), t)`.
///
/// It makes no pointer type in a store that is shared. No pointer is
/// among the types of an interface with type terms, which is no type
/// of a value.
#[must_use]
pub fn pointer_implements(store: &Store, base: TypeId, t: TypeId) -> bool {
    let mut cx = Compare::new(store);
    let under_base = cx.under(In::plain(base));
    if invalid(under_base) || invalid(cx.under(In::plain(t))) {
        return true;
    }
    let Some((at, env)) = cx.interface(In::plain(t)) else {
        return false;
    };
    let set = cx.interface_set(at, env);
    if set.is_empty() || !set.terms.is_all() {
        return false;
    }
    // Go looks for invalid embedded fields behind the pointer only.
    let is_struct = under_base.map(|under| store.types.get(under.typ));
    pointer_has(&mut cx, base, &set.methods)
        || matches!(is_struct, Some(Type::Struct(_)))
            && embeds_invalid(&cx, base, &mut Nesting::default())
}
