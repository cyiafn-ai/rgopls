//! Methods of instances where the records do not reach: how much a
//! question makes, how often it is asked, and what is asked of a type
//! that has no methods.

use super::machine::{Item, Machine};
use crate::{
    Basic, Lookup, Type, TypeId, expand_method, lookup_field_or_method, method_set, num_methods,
    settled,
};

/// `G[P any]` over `[]P`, kept as 1, with the methods `Get() R` of
/// `G[R]`, `Set(x R)` of `*G[R]` and `Len() int` of `G[R]`, and its
/// instance with `int`.
const INSTANCE: &str = "tname:1:G niltype named keep:1 univ:any tparam:1:P keep:2 load:1 load:2 \
    settparams:1 load:2 slice setunder \
    univ:any tparam:1:R keep:6 load:1 load:6 inst:1:0 var:1:r swap load:6 param:1: \
    sig:0:1:0:1:1:0 func:1:Get addmethod \
    univ:any tparam:1:R keep:7 load:1 load:7 inst:1:0 pointer var:1:r swap load:7 param:1:x \
    sig:1:0:0:1:1:0 func:1:Set addmethod \
    univ:any tparam:1:R keep:9 load:1 load:9 inst:1:0 var:1:r swap basic:2 param:1: \
    sig:0:1:0:1:1:0 func:1:Len addmethod \
    basic:2 inst:1:0";

/// A machine with the instance, and a pointer to the instance.
fn instance() -> (Machine, TypeId) {
    let mut machine = Machine::new();
    let Some(Item::Type(Some(made))) = machine.run(INSTANCE) else {
        panic!("no instance");
    };
    let pointer = machine.store.types.push(Type::Pointer(made));
    (machine, pointer)
}

#[test]
fn a_type_that_is_not_defined_has_no_methods() {
    let (mut machine, pointer) = instance();
    let store = &mut machine.store;
    for typ in [Basic::Int.id(), pointer] {
        assert_eq!(num_methods(store, typ), 0);
        assert_eq!(expand_method(store, typ, 0), None);
    }
}

#[test]
fn a_lookup_makes_the_method_it_finds_and_no_other() {
    let (mut machine, pointer) = instance();
    let [pkg, ..] = machine.pkgs;
    let store = &mut machine.store;
    let mut find = |text: &'static str| {
        let found = settled(store, |store| {
            lookup_field_or_method(store, pointer, false, (Some(pkg), text))
        });
        let Lookup::Found { obj, .. } = found else {
            panic!("no method {text}");
        };
        (obj, store.objects.len())
    };
    let (get, first) = find("Get");
    assert_eq!(find("Get"), (get, first));
    let (set, second) = find("Set");
    assert_ne!(get, set);
    // A method is an object, its function type and its receiver.
    assert!(second > first);
    assert_eq!(find("Get"), (get, second));
    assert_eq!(find("Set"), (set, second));
}

#[test]
fn a_method_set_is_asked_once_more_for_all_methods_of_an_instance() {
    let (mut machine, pointer) = instance();
    let mut asked = 0;
    let count = settled(&mut machine.store, |store| {
        asked += 1;
        method_set(store, pointer).selections().len()
    });
    // Once for the underlying type of the instance, once for its
    // methods, and once for the answer.
    assert_eq!((count, asked), (3, 3));
    let again = settled(&mut machine.store, |store| {
        asked += 1;
        method_set(store, pointer).selections().len()
    });
    assert_eq!((again, asked), (3, 4));
}
