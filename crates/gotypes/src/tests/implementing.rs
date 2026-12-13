//! What is observed for `impl` and `sat` (whether a type implements an
//! interface or satisfies a constraint), `assert` (whether a value of
//! an interface can have a type), `core` (the underlying type that a
//! type set shares) and `valid` (an instance that is validated).

use super::machine::{Item, Machine, Word};
use crate::commonunder::common;
use crate::compare::{Compare, In};
use crate::implements::{Rule, asserts, check, holds, unassertable};
use crate::{Qualifier, TypeId, instantiate_checked, missing_cause, type_string, unmet_cause};

/// The answer of a question with the text of what it found, if it
/// found something: `!` where Go panics, also for the text.
fn verdict<T>(broken: bool, found: Option<T>, text: impl Fn(&T) -> Option<String>) -> String {
    let cause = match found {
        _ if broken => None,
        None => return "true".to_owned(),
        Some(found) => text(&found),
    };
    cause.map_or_else(|| "!".to_owned(), |cause| format!("false {cause}"))
}

/// What the function of Go's API says where the type on top has an
/// interface under it.
fn public(machine: &Machine, top: TypeId, ask: impl Fn(&mut Compare<'_>) -> bool) -> String {
    let mut cx = Compare::new(&machine.store);
    let top = In::plain(top);
    if cx.interface(top).is_none() {
        // Go asks a type parameter for its constraint.
        let unbound = cx.is_type_param(top) && cx.under(top).is_none();
        return if unbound { "!" } else { "-" }.to_owned();
    }
    let answer = ask(&mut cx);
    if cx.broken() {
        "!".to_owned()
    } else {
        answer.to_string()
    }
}

/// The two types of a question: what is under the top, and the top.
fn pair(machine: &mut Machine, top: Item) -> Option<(TypeId, TypeId)> {
    let Item::Type(Some(top)) = top else {
        return None;
    };
    Some((machine.some_type()?, top))
}

/// The answer of an `impl` record, or with `constraint` of a `sat`
/// record. None where Go panics before it asks.
pub fn of_impl(machine: &mut Machine, top: Item, constraint: bool) -> Option<String> {
    let (v, t) = pair(machine, top)?;
    let store = &machine.store;
    let mut cx = Compare::new(store);
    let unmet = check(&mut cx, v, t, Rule::of(constraint));
    let inner = verdict(cx.broken(), unmet, |unmet| {
        unmet_cause(store, (v, t), unmet, constraint, Qualifier::Path)
    });
    let public = public(machine, t, |cx| holds(cx, v, t, constraint));
    Some(format!("{public} {inner}"))
}

/// The answer of an `assert` record. None where Go panics before it
/// asks.
pub fn of_assert(machine: &mut Machine, top: Item) -> Option<String> {
    let (t, v) = pair(machine, top)?;
    let store = &machine.store;
    let mut cx = Compare::new(store);
    let lacking = unassertable(&mut cx, v, t);
    let inner = verdict(cx.broken(), lacking, |lacking| {
        missing_cause(store, t, lacking, Qualifier::Path)
    });
    let public = public(machine, v, |cx| asserts(cx, v, t));
    Some(format!("{public} {inner}"))
}

/// The answer of a `core` record. None where Go panics.
pub fn of_core(machine: &Machine, typ: TypeId) -> Option<String> {
    let store = &machine.store;
    let mut cx = Compare::new(store);
    let shared = common(&mut cx, typ);
    if cx.broken() {
        return None;
    }
    Some(match shared {
        Ok(under) => type_string(store, Some(under), Qualifier::Path),
        Err(none) => format!("none {}", none.text(store, Qualifier::Path)),
    })
}

/// The answer of a `valid` record for the last word of its program,
/// `check:2:1`, with the type arguments and under them the generic
/// type on the stack. None where Go panics.
pub fn of_valid(machine: &mut Machine, word: &str) -> Option<String> {
    let word = Word(word.split(':').collect());
    let targs = machine.types(word.count(1)?)?;
    let orig = machine.some_type()?;
    let ctxt = *machine.ctxts.get(word.count(2)?)?;
    let made = instantiate_checked(&mut machine.store, ctxt, orig, &targs)?;
    let store = &machine.store;
    Some(match made {
        Ok(made) => format!("ok {}", type_string(store, Some(made), Qualifier::Path)),
        Err(refused) => {
            let text = refused.text(store, orig)?;
            if let crate::Refused::Argument { index, .. } = refused {
                format!("arg={index} {text}")
            } else {
                format!("refused {text}")
            }
        }
    })
}
