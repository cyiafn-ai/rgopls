//! Type parameters that a checker declares before it reads their
//! constraints: what a question about one needs, how it gets it, and
//! the need that nobody fulfils.

use gosyntax::ast::Pos;

use crate::{
    Basic, Interface, Need, Object, Store, Type, TypeId, declare_type_param, fill_interface,
    is_type_param, new_package, set_bound, settle_bound, settled, type_set, under,
};

/// A type parameter `P` of a checker that reads a package, without a
/// constraint yet.
fn param(store: &mut Store) -> TypeId {
    let pkg = new_package(store, "p", "p");
    store.types.watch().read(Some((pkg, true)));
    let name = store.names.intern("P");
    let obj = store
        .objects
        .push(Object::type_name(Pos::NONE, Some(pkg), name));
    declare_type_param(store, obj)
}

/// How many terms the type set of the interface `typ` has, if it is
/// one that a constraint was put into.
fn implicit_terms(store: &Store, typ: Option<TypeId>) -> Option<usize> {
    let Type::Interface(interface) = store.types.get(typ?) else {
        return None;
    };
    assert!(store.types.interface(interface).implicit);
    Some(type_set(store, typ?)?.terms.terms().len())
}

#[test]
fn a_constraint_that_is_no_interface_is_wanted_and_then_put_into_one() {
    let mut store = Store::new();
    let p = param(&mut store);
    assert!(is_type_param(&store, p));
    set_bound(&mut store, p, Basic::Int.id());
    assert_eq!(under(&store, p), None);
    assert_eq!(store.instances.pending(), Some(Need::Bound(p)));
    let found = settled(&mut store, |store| under(store, p));
    assert_eq!(implicit_terms(&store, found), Some(1));
    assert_eq!(store.instances.pending(), None);
    assert_eq!(under(&store, p), found);
    assert_eq!(store.instances.pending(), None);
}

#[test]
fn a_question_that_is_not_asked_again_leaves_a_stray() {
    let mut store = Store::new();
    let p = param(&mut store);
    set_bound(&mut store, p, Basic::Int.id());
    assert!(!store.instances.take_stray());
    assert_eq!(under(&store, p), None);
    assert!(store.instances.take_stray());
    assert!(!store.instances.take_stray());
    assert_eq!(under(&store, p), None);
    let found = settled(&mut store, |store| under(store, p));
    assert!(found.is_some());
    assert!(store.instances.take_stray());
    assert_eq!(settled(&mut store, |store| under(store, p)), found);
    assert!(!store.instances.take_stray());
}

#[test]
fn a_constraint_that_is_an_interface_is_what_is_under_the_type_parameter() {
    let mut store = Store::new();
    let p = param(&mut store);
    let interface = store.types.push_interface(Interface::EMPTY);
    fill_interface(&mut store, interface, &mut [], &[Basic::Int.id()]);
    set_bound(&mut store, p, interface);
    assert_eq!(under(&store, p), Some(interface));
    assert!(!store.instances.take_stray());
    assert!(settle_bound(&mut store, p));
    assert_eq!(under(&store, p), Some(interface));
}

#[test]
fn a_type_parameter_without_a_constraint_settles_on_the_empty_interface() {
    let mut store = Store::new();
    let p = param(&mut store);
    assert!(settle_bound(&mut store, p));
    let found = under(&store, p);
    assert!(matches!(
        found.map(|found| store.types.get(found)),
        Some(Type::Interface(_))
    ));
    assert!(!store.instances.take_stray());
    assert!(!settle_bound(&mut store, Basic::Int.id()));
}
