//! The comparison with `go/types` itself, on the programs that
//! `tools/gofixtures` records.

use std::time::Duration;

use gosyntax::literal::quote;
use gosyntax::token::is_exported;

use super::machine::{Item, Machine};
use super::{exprs, generic, implementing, inferring, members, scopes, sets, sizes, unifying};
use crate::{
    Basic, ObjId, ObjKind, Qualifier, Type, TypeId, TypeParam, fulfil, full_name, id, instance_of,
    is_alias, name, object_string, path, type_string, unalias, under,
};

/// Go's answers for the programs of the gate, but for the fields and
/// methods of types.
const RECORDED: &[u8] = include_bytes!("recorded.tsv");

/// Go's answers for the programs of the gate that ask for the fields
/// and methods of types.
const MEMBERS: &[u8] = include_bytes!("members.tsv");

/// Go's answers for the programs of the gate that make instances.
const GENERICS: &[u8] = include_bytes!("generics.tsv");

/// Go's answers for the programs of the gate about the methods of
/// instances.
const METHODS: &[u8] = include_bytes!("methods.tsv");

/// Go's answers for the programs of the gate about what implements
/// what, shared underlying types and validated instances.
const IMPLEMENTS: &[u8] = include_bytes!("implements.tsv");

/// The text of an object or a type, with full paths and as package 1
/// sees it.
fn text(machine: &Machine, item: Item) -> String {
    let [first, ..] = machine.pkgs;
    let both = [Qualifier::Path, Qualifier::RelativeTo(first)];
    let [full, relative] = both.map(|qualifier| match item {
        Item::Obj(obj) => object_string(&machine.store, obj, qualifier),
        Item::Type(typ) => type_string(&machine.store, typ, qualifier),
    });
    format!("{full} | {relative}")
}

/// What Go's methods say of an object.
fn more_of_object(machine: &Machine, obj: ObjId) -> Option<String> {
    let store = &machine.store;
    let object = store.objects.get(obj)?;
    let text = name(store, obj);
    let (id, exported) = (id(store, object.pkg, text), is_exported(text));
    let scope_of = |pkg| Some(store.packages.get(pkg)?.scope);
    let parent = if object.parent.is_none() {
        "none"
    } else if object.parent == Some(store.universe.scope) {
        "universe"
    } else if object.parent == scope_of(store.universe.unsafe_pkg) {
        "unsafe"
    } else if object.parent == object.pkg.and_then(scope_of) {
        "package"
    } else {
        "other"
    };
    let rest = match object.kind {
        ObjKind::Const(_) => format!(" val={}", store.objects.value(obj)?.exact_string()),
        ObjKind::PkgName { imported } => format!(" imported={}", path(store, imported)),
        ObjKind::TypeName => format!(" alias={}", is_alias(store, obj)),
        ObjKind::Func { .. } => format!(" full={}", full_name(store, obj)),
        ObjKind::Var { .. } => format!(
            " field={} embedded={}",
            object.is_field(),
            object.is_embedded()
        ),
        ObjKind::Label { .. } | ObjKind::Builtin(_) | ObjKind::Nil => String::new(),
    };
    Some(format!("id={id} exported={exported} parent={parent}{rest}"))
}

/// Each of `parts` after a space.
fn spaced<T: AsRef<str>>(parts: &[T]) -> String {
    parts.iter().flat_map(|part| [" ", part.as_ref()]).collect()
}

/// What Go's methods say of the kind of a type. `None` where Go panics.
fn more_of_kind(machine: &Machine, typ: TypeId) -> Option<String> {
    let store = &machine.store;
    let [first, ..] = machine.pkgs;
    let relative = Qualifier::RelativeTo(first);
    let pools = store.types.pools();
    let node = store.types.get(typ);
    Some(if let Type::Named(at) = node {
        // An instance has the methods of what it was made from.
        let orig = instance_of(store, typ).map(|instance| store.types.get(instance.orig));
        let at = if let Some(Type::Named(orig)) = orig {
            orig
        } else {
            at
        };
        let methods = store.types.named(at)?.methods.of(&pools.objs);
        let names: Vec<&str> = methods.iter().map(|&method| name(store, method)).collect();
        format!(" methods={}{}", methods.len(), spaced(&names))
    } else if let Type::Struct(strukt) = node {
        let tags = strukt.tags().of(&pools.tags);
        let quoted: Vec<String> = (0..strukt.fields.len())
            .map(|at| quote(tags.get(at).map_or("", |&tag| store.names.get(tag))))
            .collect();
        spaced(&quoted)
    } else if let Type::TypeParam(param) = node {
        // Go computes the underlying type from the constraint first.
        param.bound?;
        let index = if param.index == TypeParam::UNBOUND {
            "-1".to_owned()
        } else {
            param.index.to_string()
        };
        let constraint = type_string(store, param.bound, relative);
        format!(" index={index} constraint={constraint}")
    } else if let Type::Alias(_) = node {
        let actual = type_string(store, Some(unalias(store, typ)), relative);
        format!(" unalias={actual}")
    } else if let Type::Basic(basic) = node {
        let (kind, info) = (basic.kind_number(), basic.info().bits());
        format!(" kind={kind} info={info} name={}", basic.name())
    } else {
        String::new()
    })
}

/// What is observed of the result of a program.
fn observe(machine: &Machine, what: &str, item: Item) -> Option<String> {
    if what == "text" {
        return Some(text(machine, item));
    }
    let [first, ..] = machine.pkgs;
    match item {
        Item::Obj(obj) => more_of_object(machine, obj),
        Item::Type(None) => None,
        Item::Type(Some(typ)) => {
            if generic::fails(machine, typ) {
                return None;
            }
            let kind = more_of_kind(machine, typ)?;
            let under = under(&machine.store, typ).map_or_else(
                || "<nil>".to_owned(),
                |under| type_string(&machine.store, Some(under), Qualifier::RelativeTo(first)),
            );
            Some(format!("under={under}{kind}"))
        }
    }
}

/// What is observed of the result `top` of `program`. `None` where Go
/// panics.
fn observed(machine: &mut Machine, what: &str, program: &str, top: Option<Item>) -> Option<String> {
    match (what, top?) {
        ("same", top) => sets::of_pair(machine, top),
        ("missing", top) => members::of_missing(machine, top),
        ("impl" | "sat", top) => implementing::of_impl(machine, top, what == "sat"),
        ("assert", top) => implementing::of_assert(machine, top),
        (_, Item::Type(None)) => Some("nil".to_owned()),
        ("set", Item::Type(Some(typ))) => sets::of_type(machine, typ),
        ("size", Item::Type(Some(typ))) => Some(sizes::of_type(machine, typ)),
        ("look", Item::Type(Some(typ))) => Some(members::of_look(machine, typ, program)),
        ("mset", Item::Type(Some(typ))) => Some(members::of_mset(machine, typ, program)),
        ("inst", Item::Type(Some(typ))) => generic::of_inst(machine, typ),
        ("meth", Item::Type(Some(typ))) => generic::of_meth(machine, typ),
        ("core", Item::Type(Some(typ))) => implementing::of_core(machine, typ),
        (_, item) => observe(machine, what, item),
    }
}

/// What answers the last word of a program after the program before
/// it has run.
type Last = fn(&mut Machine, &str) -> Option<String>;

/// The answer of a record whose program ends in a word of its own,
/// which `last` answers.
fn ending(program: &str, last: Last) -> String {
    let mut machine = Machine::new();
    let answer = program.rsplit_once(' ').and_then(|(program, word)| {
        let top = machine.run(program)?;
        machine.stack.push(top);
        last(&mut machine, word)
    });
    recorded::shorten(answer.unwrap_or_else(|| "panic".to_owned()))
}

/// The answer for the input of a record.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let (what, program) = input.split_once(' ').unwrap_or((&input, ""));
    if what == "scopes" {
        return recorded::shorten(scopes::answer(program));
    }
    if what == "sizesfor" {
        return sizes::of_compiler(program).unwrap_or_else(|| "panic".to_owned());
    }
    if what == "expr" {
        let answer = exprs::of_expr(program);
        return recorded::shorten(answer.unwrap_or_else(|| "panic".to_owned()));
    }
    if what == "valid" {
        return ending(program, implementing::of_valid);
    }
    if what == "unify" {
        return ending(program, unifying::of_unify);
    }
    if what == "infer" {
        return ending(program, inferring::of_infer);
    }
    let mut machine = Machine::new();
    let top = machine.run(program);
    let below = machine.stack.last().copied();
    // Go expands an instance and makes its methods when it asks for
    // them. Here the question is asked again after what it needed is
    // made.
    let answer = loop {
        machine.stack.extend(below);
        let answer = observed(&mut machine, what, program, top);
        if !fulfil(&mut machine.store) {
            break answer;
        }
    };
    let answer = answer.unwrap_or_else(|| "panic".to_owned());
    recorded::shorten(answer)
}

/// Go's answers for the programs of the gate that unify types.
const UNIFY: &[u8] = include_bytes!("unify.tsv");

/// Go's answers for the programs of the gate that infer type arguments.
const INFER: &[u8] = include_bytes!("infer.tsv");

/// Go's answers for the sources of the gate that are written as
/// expressions.
const EXPRS: &[u8] = include_bytes!("exprs.tsv");

/// How long the comparison of the gate may take. It takes a second, and
/// a wrong loop may never end.
const LIMIT: Duration = Duration::from_secs(30);

#[test]
fn the_recorded_answers_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, RECORDED, answer).unwrap();
    assert!(count > 3000, "only {count} records");
}

#[test]
fn the_recorded_members_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, MEMBERS, answer).unwrap();
    assert!(count > 1500, "only {count} records");
}

#[test]
fn the_recorded_instances_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, GENERICS, answer).unwrap();
    assert!(count > 1800, "only {count} records");
}

#[test]
fn the_recorded_methods_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, METHODS, answer).unwrap();
    assert!(count > 1200, "only {count} records");
}

#[test]
fn the_recorded_implements_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, IMPLEMENTS, answer).unwrap();
    assert!(count > 3000, "only {count} records");
}

#[test]
fn the_recorded_unifications_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, UNIFY, answer).unwrap();
    assert!(count > 1500, "only {count} records");
}

#[test]
fn the_recorded_inferences_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, INFER, answer).unwrap();
    assert!(count > 1500, "only {count} records");
}

#[test]
fn the_recorded_expressions_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, EXPRS, answer).unwrap();
    assert!(count > 2000, "only {count} records");
}

#[test]
fn a_recorded_file_agrees() {
    recorded::compare_file("GOTYPES_FIXTURES", answer).unwrap();
}

#[test]
fn the_invalid_type_is_the_first() {
    assert_eq!(Basic::Invalid.id().index(), 0);
}
