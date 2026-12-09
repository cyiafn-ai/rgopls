//! What is observed of a type for `look` (the lookup of fields and
//! methods and the selections), `mset` (the method sets of it and of a
//! pointer to it) and `missing` (the method of an interface it lacks).

use std::fmt::Write as _;

use super::machine::{Item, Machine, Word};
use crate::compare::Compare;
use crate::lookup::{Lookup, Wanted, member};
use crate::methodset::methods_of;
use crate::missing::missing;
use crate::{
    Path, PkgId, Qualifier, Type, TypeId, Why, id, lookup_selection, name, object_string,
    selection_string,
};

/// The names that a program gives to fields, functions and types, the
/// first six of them, and two that it does not.
fn candidates(program: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for word in program.split(' ') {
        let word = Word(word.split(':').collect());
        let gives = matches!(word.0.first(), Some(&("field" | "func" | "tname")));
        if let Some(name) = word.text(2).filter(|_| gives)
            && names.len() < 6
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names.extend(["_", "Missing"].map(str::to_owned));
    names
}

/// A package that asks for a name, after its number in a program.
type Asker = (usize, Option<PkgId>);

/// The packages that ask for a name.
fn askers(machine: &Machine) -> [Asker; 3] {
    let [first, second, ..] = machine.pkgs;
    [(1, Some(first)), (2, Some(second)), (0, None)]
}

/// A name as a part of a word of a program, as the recorder's `escape`.
fn escape(text: &str) -> String {
    let mut out = String::new();
    for &byte in text.as_bytes() {
        if byte <= b' ' || byte >= 0x7f || byte == b'%' || byte == b':' {
            write!(out, "%{byte:02x}").unwrap();
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

/// A way as Go prints a list of numbers.
fn way(index: &Path) -> String {
    let parts: Vec<String> = index.as_slice().iter().map(u32::to_string).collect();
    format!("[{}]", parts.join(" "))
}

/// What one lookup finds, or nothing where it finds nothing.
fn found(
    machine: &Machine,
    typ: TypeId,
    addressable: bool,
    wanted: (Option<PkgId>, &str),
) -> String {
    let store = &machine.store;
    let [first, ..] = machine.pkgs;
    let relative = Qualifier::RelativeTo(first);
    let mut cx = Compare::new(store);
    let (pkg, text) = wanted;
    let answer = member(
        &mut cx,
        typ,
        addressable,
        &Wanted::new(store, pkg, text, false),
    );
    if cx.broken() {
        return "!".to_owned();
    }
    match answer {
        Lookup::Found {
            obj,
            index,
            indirect,
        } => {
            let mut text = format!(
                "{} {indirect} {}",
                way(&index),
                object_string(store, obj, relative)
            );
            if let Some(selection) = lookup_selection(store, typ, addressable, wanted) {
                let Some(selected) = selection_string(store, &selection, relative) else {
                    return "!".to_owned();
                };
                text.push(' ');
                text.push_str(&selected);
            }
            text
        }
        Lookup::Ambiguous(index) => format!("A{}", way(&index)),
        Lookup::NeedsPointer => "P".to_owned(),
        Lookup::Missing => String::new(),
    }
}

/// The answer of a `look` record.
pub fn of_look(machine: &Machine, typ: TypeId, program: &str) -> String {
    let mut parts = Vec::new();
    for name in candidates(program) {
        let asked = askers(machine).into_iter();
        let asked = asked.flat_map(|asker| [(asker, false), (asker, true)]);
        parts.extend(asked.filter_map(|((number, pkg), addressable)| {
            let found = found(machine, typ, addressable, (pkg, &name));
            let key = format!("{}@{number}{addressable}={found}", escape(&name));
            (!found.is_empty()).then_some(key)
        }));
    }
    parts.join(";")
}

/// The selections of the method set of a type, and where its lookup
/// finds each of `names`. `!` where Go panics.
fn set_text(machine: &Machine, typ: TypeId, names: &[String]) -> String {
    let store = &machine.store;
    let [first, ..] = machine.pkgs;
    let relative = Qualifier::RelativeTo(first);
    let mut cx = Compare::new(store);
    let set = methods_of(&mut cx, typ);
    if cx.broken() {
        return "!".to_owned();
    }
    let texts: Option<Vec<String>> = set
        .selections()
        .iter()
        .map(|selection| {
            let text = selection_string(store, selection, relative)?;
            Some(format!(
                "{} {} {text}",
                way(&selection.index),
                selection.indirect
            ))
        })
        .collect();
    let Some(mut parts) = texts else {
        return "!".to_owned();
    };
    for text in names {
        for (number, pkg) in askers(machine) {
            let Some(selection) = set.lookup(store, pkg, text) else {
                continue;
            };
            let owner = store
                .objects
                .get(selection.obj)
                .and_then(|object| object.pkg);
            let id = id(store, owner, name(store, selection.obj));
            parts.push(format!("{}@{number}={id}", escape(text)));
        }
    }
    parts.join(";")
}

/// The answer of an `mset` record.
pub fn of_mset(machine: &mut Machine, typ: TypeId, program: &str) -> String {
    let names = candidates(program);
    let pointer = machine.store.types.push(Type::Pointer(typ));
    let [own, behind] = [typ, pointer].map(|typ| set_text(machine, typ, &names));
    format!("{own} | {behind}")
}

/// Why a method is missing, in the words of the recorder.
fn why(machine: &Machine, why: Why) -> String {
    match why {
        Why::NotFound => "notFound".to_owned(),
        Why::WrongName(have) => format!("wrongName {}", name(&machine.store, have)),
        Why::Unexported(_) => "unexported".to_owned(),
        Why::WrongType(_) => "wrongSig".to_owned(),
        Why::Ambiguous => "ambigSel".to_owned(),
        Why::PointerReceiver => "ptrRecv".to_owned(),
        Why::Field => "field".to_owned(),
    }
}

/// The answer of a `missing` record for the interface on top and the
/// type under it. None where Go panics before it asks.
pub fn of_missing(machine: &mut Machine, top: Item) -> Option<String> {
    let Item::Type(Some(iface)) = top else {
        return None;
    };
    let v = machine.typ()?.0;
    let store = &machine.store;
    let parts = [false, true].map(|fixed| {
        let mut cx = Compare::new(store);
        let lacking = v.map(|v| missing(&mut cx, v, iface, fixed));
        match lacking {
            Some(_) if cx.broken() => "!".to_owned(),
            None => "!".to_owned(),
            Some(None) => "nil none".to_owned(),
            Some(Some(lacking)) => {
                let owner = store
                    .objects
                    .get(lacking.method)
                    .and_then(|object| object.pkg);
                let id = id(store, owner, name(store, lacking.method));
                format!(
                    "{id} {} {}",
                    lacking.wrong_type(),
                    why(machine, lacking.why)
                )
            }
        }
    });
    let [first, second] = parts;
    let second = if first == second { "=" } else { &second };
    Some(format!("{first} | {second}"))
}
