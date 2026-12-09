//! What the recorder observes of type sets, predicates and identity.

use super::machine::{Item, Machine};
use crate::compare::{Compare, In};
use crate::identical::{same, same_but_tags};
use crate::nesting::Nesting;
use crate::predicates::{comparable_type, nil_in, specific};
use crate::{
    Info, Qualifier, Store, Terms, Type, TypeId, TypeSet, all_basic, default_type, has_name,
    is_basic, is_generic, is_interface, is_type_lit, is_type_param, is_typed, is_untyped_numeric,
    is_valid, max_type, object_string, type_string, under,
};

/// The text of a type set, as Go's `_TypeSet.String` with words for its
/// two signs.
pub fn set_text(machine: &Machine, set: &TypeSet) -> String {
    let store = &machine.store;
    if set.is_empty() {
        return "none".to_owned();
    }
    if set.is_all() {
        return "all".to_owned();
    }
    let mut parts = Vec::new();
    if set.comparable {
        parts.push("comparable".to_owned());
    }
    let methods = set.methods.iter();
    parts.extend(methods.map(|method| object_string(store, method.obj, Qualifier::Path)));
    let terms: Vec<String> = set
        .terms
        .terms()
        .iter()
        .map(|term| {
            let text = type_string(store, Some(term.at.typ), Qualifier::Path);
            format!("{}{text}", if term.tilde { "~" } else { "" })
        })
        .collect();
    if matches!(set.terms, Terms::Of(_)) {
        parts.push(terms.join(" | "));
    }
    format!("{{{}}}", parts.join("; "))
}

/// A predicate over the flags of a basic type.
type Holds = fn(&Store, TypeId, Info) -> bool;

/// A mask of the flags of a basic type that `holds` is true for.
fn infos(machine: &Machine, typ: TypeId, holds: Holds) -> u8 {
    let flags = [
        Info::BOOLEAN,
        Info::INTEGER,
        Info::UNSIGNED,
        Info::FLOAT,
        Info::COMPLEX,
        Info::STRING,
        Info::UNTYPED,
    ];
    flags
        .iter()
        .filter(|&&flag| holds(&machine.store, typ, flag))
        .fold(0, |mask, flag| mask | flag.bits())
}

/// The answer of a `set` record. None where Go panics.
pub fn of_type(machine: &Machine, typ: TypeId) -> Option<String> {
    let store = &machine.store;
    let [first, ..] = machine.pkgs;
    let mut cx = Compare::new(store);
    let at = In::plain(typ);
    let comparable = comparable_type(&mut cx, at, true, &mut Nesting::default());
    let nil = nil_in(&mut cx, at);
    drop(specific(&mut cx, at));
    let flags = [
        has_name(store, typ),
        is_type_lit(store, typ),
        is_typed(store, typ),
        is_untyped_numeric(store, typ),
        is_interface(store, typ),
        is_type_param(store, typ),
        is_generic(store, typ),
        is_valid(store, typ),
    ];
    let flags: String = flags.map(|flag| if flag { "1" } else { "0" }).concat();
    let default = type_string(
        store,
        Some(default_type(store, typ)),
        Qualifier::RelativeTo(first),
    );
    let mut answer = format!(
        "c={comparable} n={nil} is={:02x} all={:02x} f={flags} d={default}",
        infos(machine, typ, is_basic),
        infos(machine, typ, all_basic),
    );
    let interface = under(store, typ).map(|under| store.types.get(under));
    if let Some(Type::Interface(interface)) = interface {
        let set = cx.interface_set(interface, crate::Env::NONE);
        answer.push_str(" s=");
        answer.push_str(&set_text(machine, &set));
    }
    (!cx.broken()).then_some(answer)
}

/// The answer of a `same` record for the two types on top of the stack.
/// None where Go panics.
pub fn of_pair(machine: &mut Machine, top: Item) -> Option<String> {
    let Item::Type(y) = top else {
        return None;
    };
    let x = machine.typ()?.0;
    let store = &machine.store;
    let mut cx = Compare::new(store);
    let (first, second) = (x.map(In::plain), y.map(In::plain));
    let answers = [
        same(&mut cx, first, second),
        same(&mut cx, second, first),
        same_but_tags(&mut cx, first, second),
    ];
    let max = x.zip(y).and_then(|(x, y)| max_type(store, x, y));
    let max = max.map_or_else(
        || "nil".to_owned(),
        |max| type_string(store, Some(max), Qualifier::Path),
    );
    let [forth, back, untagged] = answers;
    (!cx.broken()).then(|| format!("{forth} {back} {untagged} max={max}"))
}
