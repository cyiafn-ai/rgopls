//! The cases of `impl/`, `assert/`, `valid/` and `core/`: what an
//! assignment to an interface, a type assertion, a use `G[T]` whose
//! type argument is checked and an operand of a type parameter ask.

use std::error::Error;
use std::hint::black_box;

use gosyntax::ast::Pos;
use gotypes::{
    Basic, Object, PkgId, Store, Term, Type, TypeId, assertable_to, common_under, implements,
    instantiate_checked, new_context, new_interface, new_named, new_type_param, satisfies,
    set_type_params, set_underlying,
};
use stopwatch::report;

use super::generics::argument;
use super::{
    COUNT, REFUSED, declares, methods, named, named_over, package, record, strukt, with_plain,
};

/// The type `comparable`.
fn comparable(store: &Store) -> Option<TypeId> {
    store.objects.get(store.universe.comparable)?.typ
}

/// The generic type `H[P comparable]` over a struct of a `P` and seven
/// `int`.
fn bounded(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let obj = declares(store, pkg, "H");
    let generic = new_named(store, obj, None, &[])?;
    let obj = declares(store, pkg, "P");
    let bound = comparable(store);
    let param = new_type_param(store, obj, bound)?;
    if !set_type_params(store, generic, &[param]) {
        return None;
    }
    let int = Basic::Int.id();
    let fields = record(store, pkg, [param, int, int, int, int, int, int, int])?;
    set_underlying(store, generic, fields).then_some(generic)
}

/// How many of `count` instances of `H`, each with an array type of
/// its own for `P`, are made when the type argument is checked.
fn validated(count: usize) -> Option<usize> {
    let (mut store, pkg, _) = package()?;
    let orig = bounded(&mut store, pkg)?;
    let ctxt = new_context(&mut store);
    let made = |&len: &usize| {
        let targ = argument(&mut store, len);
        let made = instantiate_checked(&mut store, ctxt, orig, &[targ]);
        matches!(made, Some(Ok(_)))
    };
    Some((0..count).filter(made).count())
}

/// An interface of the types under each of `basics`.
fn under_any_of(store: &mut Store, basics: &[Basic]) -> Option<TypeId> {
    let terms: Vec<Term> = basics
        .iter()
        .map(|basic| Term {
            tilde: true,
            typ: basic.id(),
        })
        .collect();
    let union = store.types.union(&terms);
    new_interface(store, &[], &[union])
}

/// A type parameter whose type set is `~[]int | S`, where `S` is a
/// defined type over `[]int`.
pub fn slices(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let slice = store.types.push(Type::Slice(Basic::Int.id()));
    let defined = named_over(store, pkg, "S", slice)?;
    let terms = [(true, slice), (false, defined)].map(|(tilde, typ)| Term { tilde, typ });
    let union = store.types.union(&terms);
    let bound = new_interface(store, &[], &[union])?;
    let obj = declares(store, pkg, "E");
    new_type_param(store, obj, Some(bound))
}

/// The cases that ask whether a type implements an interface or
/// satisfies a constraint, make checked instances and find the
/// underlying type that a type set shares.
pub fn implementing() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, plain) = with_plain().ok_or("the store is full")?;
    let typ = named(&mut store, pkg, "T", plain).ok_or("no type")?;
    let five = methods(&mut store, pkg, plain);
    let wanted = new_interface(&mut store, &five, &[]).ok_or("no interface")?;
    let name = store.names.intern("m5");
    let sixth = Object::func(Pos::NONE, Some(pkg), name).of(Some(plain));
    let sixth = store.objects.push(sixth);
    let mut six = five.to_vec();
    six.push(sixth);
    let more = new_interface(&mut store, &six, &[]).ok_or("no interface")?;
    let basics = [Basic::Int, Basic::String, Basic::Float64];
    let numbers = under_any_of(&mut store, &basics).ok_or("no interface")?;
    let float = named_over(&mut store, pkg, "F", Basic::Float64.id()).ok_or("no type")?;
    let fields = strukt(&mut store, pkg).ok_or("no struct")?;
    let comparable = comparable(&store).ok_or("no comparable")?;
    let shared = slices(&mut store, pkg).ok_or("no type parameter")?;
    let store = &store;
    let pairs = [("impl/methods", typ, wanted), ("impl/lacks", typ, more)];
    for (name, v, t) in pairs {
        report(name, || {
            usize::from(implements(store, black_box(v), black_box(t)))
        })?;
    }
    let pairs = [
        ("impl/terms", float, numbers),
        ("impl/comparable", fields, comparable),
    ];
    for (name, v, t) in pairs {
        report(name, || {
            usize::from(satisfies(store, black_box(v), black_box(t)))
        })?;
    }
    report("assert/to", || {
        usize::from(assertable_to(store, black_box(wanted), black_box(typ)))
    })?;
    report("core/union", || {
        usize::from(common_under(store, black_box(shared)).is_ok())
    })?;
    report("valid/make", || {
        validated(black_box(COUNT)).unwrap_or(REFUSED)
    })?;
    Ok(())
}
