//! The texts that Go's errors give for a method that is missing and
//! for a type that does not implement an interface: the causes of
//! Go's `missingMethod` and `implements`.

use std::fmt::Write as _;

use crate::compare::{Compare, In};
use crate::declare::name;
use crate::id::{ObjId, TypeId};
use crate::identical::same;
use crate::implements::Unmet;
use crate::missing::{Missing, Why};
use crate::objstring::func_string;
use crate::store::Store;
use crate::types::Type;
use crate::typestring::{Qualifier, type_string, write_type};

/// The type that `typ` points to, if it has a pointer to an interface
/// under it: Go's `isInterfacePtr`.
fn interface_behind(cx: &Compare<'_>, typ: TypeId) -> Option<TypeId> {
    let under = cx.under(In::plain(typ))?;
    let Type::Pointer(base) = cx.store().types.get(under.typ) else {
        return None;
    };
    cx.interface(In::plain(base)).map(|_| base)
}

/// What Go says of a pointer to an interface, where no pointer can
/// have methods: Go's `interfacePtrError`.
fn pointer_error(cx: &Compare<'_>, (typ, base): (TypeId, TypeId), qualifier: Qualifier) -> String {
    let text = type_string(cx.store(), Some(typ), qualifier);
    let kind = if cx.is_type_param(In::plain(base)) {
        "type parameter, not type parameter"
    } else {
        "interface, not interface"
    };
    format!("type {text} is pointer to {kind}")
}

/// The method that a type has and the one that is wanted, as they
/// follow a cause, where their texts differ: without packages, and if
/// those are one text, with them. Nothing where both are one text,
/// which two type parameters of one name make.
fn have_want(store: &Store, have: ObjId, want: ObjId, qualifier: Qualifier) -> Option<String> {
    for packages in [false, true] {
        let have = func_string(store, have, qualifier, packages)?;
        let want = func_string(store, want, qualifier, packages)?;
        if have != want {
            return Some(format!("\n\t\thave {have}\n\t\twant {want}"));
        }
    }
    Some(String::new())
}

/// Why the type `v` lacks a method of the interface `t`, as the cause
/// of Go's `missingMethod` says it, in parentheses. `None` where Go
/// panics for the text.
#[must_use]
pub fn missing_cause(
    store: &Store,
    v: TypeId,
    lacking: &Missing,
    qualifier: Qualifier,
) -> Option<String> {
    let cx = Compare::new(store);
    let method = name(store, lacking.method);
    let pair = |have| have_want(store, have, lacking.method, qualifier);
    let typ = || type_string(store, Some(v), qualifier);
    let text = match lacking.why {
        // Go also asks whether the interface is a pointer to one,
        // which it cannot be where a method of it is missing.
        Why::NotFound => interface_behind(&cx, v).map_or_else(
            || format!("(missing method {method})"),
            |base| format!("({})", pointer_error(&cx, (v, base), qualifier)),
        ),
        Why::WrongName(have) => format!("(missing method {method}){}", pair(have)?),
        Why::Unexported(_) => format!("(unexported method {method})"),
        Why::WrongType(have) => format!("(wrong type for method {method}){}", pair(have)?),
        Why::Ambiguous => format!("(ambiguous selector {}.{method})", typ()),
        Why::PointerReceiver => format!("(method {method} has pointer receiver)"),
        Why::Field => format!("({}.{method} is a field, not a method)", typ()),
    };
    (!cx.broken()).then_some(text)
}

/// Whether the interface or union `within` names `typ` in an embedded
/// element or a term, whether its type set has the type or not: Go's
/// `mentions`.
fn mentions(cx: &mut Compare<'_>, within: TypeId, typ: TypeId) -> bool {
    let types = &cx.store().types;
    let pools = types.pools();
    let node = types.get(within);
    if let Type::Interface(at) = node {
        let embeddeds = types.interface(at).embeddeds.of(&pools.types);
        return embeddeds.iter().any(|&inner| mentions(cx, inner, typ));
    }
    if let Type::Union(terms) = node {
        let terms = terms.of(&pools.terms);
        return terms.iter().any(|term| mentions(cx, term.typ, typ));
    }
    same(cx, Some(In::plain(within)), Some(In::plain(typ)))
}

/// What Go says of a type that is in no term of the type set of the
/// interface `t`.
fn outside(
    cx: &mut Compare<'_>,
    (v, t): (&str, &str),
    types: (TypeId, TypeId),
    tilde: Option<TypeId>,
    qualifier: Qualifier,
) -> Option<String> {
    let store = cx.store();
    if let Some(tilde) = tilde {
        let tilde = type_string(store, Some(tilde), qualifier);
        return Some(format!("possibly missing ~ for {tilde} in {t}"));
    }
    let under = cx.under(In::plain(types.1))?;
    if mentions(cx, under.typ, types.0) {
        return Some(format!(
            "{t} mentions {v}, but {v} is not in the type set of {t}"
        ));
    }
    // Go writes the terms themselves with full paths.
    let (interface, env) = cx.interface(under)?;
    let set = cx.interface_set(interface, env);
    let mut list = String::new();
    for (index, term) in set.terms.terms().iter().enumerate() {
        list.push_str(if index > 0 { " | " } else { "" });
        list.push_str(if term.tilde { "~" } else { "" });
        write_type(store, &mut list, Some(term.at.typ), Qualifier::Path);
    }
    Some(format!("{v} missing in {list}"))
}

/// Why the type `v` does not implement `t`, or as a `constraint` does
/// not satisfy it, as the cause of Go's `implements` says it. `None`
/// where Go panics for the text.
#[must_use]
pub fn unmet_cause(
    store: &Store,
    types: (TypeId, TypeId),
    unmet: &Unmet,
    constraint: bool,
    qualifier: Qualifier,
) -> Option<String> {
    let mut cx = Compare::new(store);
    let verb = if constraint { "satisfy" } else { "implement" };
    let text = |typ| type_string(store, Some(typ), qualifier);
    let (v, t) = (text(types.0), text(types.1));
    let mut text = format!("{v} does not {verb} {t}");
    match *unmet {
        Unmet::NotInterface => {
            // Go asks the underlying type for its own.
            let under = cx.under(In::plain(types.1))?;
            let detail = interface_behind(&cx, under.typ).map_or_else(
                || format!("{t} is not an interface"),
                |base| pointer_error(&cx, (types.1, base), qualifier),
            );
            write!(text, " ({detail})").ok()?;
        }
        Unmet::EmptySet => text = format!("cannot {verb} {t} (empty type set)"),
        Unmet::Method(lacking) => {
            let cause = missing_cause(store, types.0, &lacking, qualifier)?;
            write!(text, " {cause}").ok()?;
        }
        Unmet::NotSubset => {}
        Unmet::NotInSet { tilde } => {
            let detail = outside(&mut cx, (&v, &t), types, tilde, qualifier)?;
            write!(text, " ({detail})").ok()?;
        }
        Unmet::NotComparable => text = format!("{v} does not {verb} comparable"),
        Unmet::Later => text = format!("{v} to {verb} comparable requires go1.20 or later"),
    }
    (!cx.broken()).then_some(text)
}
