//! Instances where the records do not reach: which types a context
//! tells apart before it compares them, what it makes when it finds an
//! instance again, how deep an expansion goes, and the order in which
//! two contexts are asked.

use super::machine::Machine;
use crate::compare::Compare;
use crate::instantiate::instance;
use crate::typehash::instance_hash;
use crate::{Basic, Type, TypeId, expand, instance_of, instantiate, settled, under};

/// `G[P any]`, kept as 1 with `P` as 2, without an underlying type.
const GENERIC: &str =
    "tname:1:G niltype named keep:1 univ:any tparam:1:P keep:2 load:1 load:2 settparams:1";

/// The type that `program` leaves on an empty stack.
fn made(machine: &mut Machine, program: &str) -> TypeId {
    machine.stack.clear();
    machine.made(program)
}

/// A machine with `G[P any]` over `under`, and `G`.
fn generic(under: &str) -> (Machine, TypeId) {
    let mut machine = Machine::new();
    let generic = made(&mut machine, &format!("{GENERIC} {under} setunder"));
    (machine, generic)
}

/// The hash of `G` with the type argument that `program` leaves.
fn hash(machine: &mut Machine, generic: TypeId, program: &str) -> Option<u64> {
    let targ = made(machine, program);
    instance_hash(&mut Compare::new(&machine.store), generic, &[targ])
}

/// Type arguments of which no two are identical. Each differs from
/// another in one thing only: the kind of type, an element, a key, a
/// direction, a length, a name, a tag, a tilde, a place.
const DIFFERENT: [&str; 34] = [
    "basic:2",
    "basic:17",
    "basic:2 slice",
    "basic:2 pointer",
    "basic:2 array:3",
    "basic:2 array:4",
    "basic:17 array:3",
    "basic:2 basic:17 map",
    "basic:17 basic:17 map",
    "basic:2 basic:2 map",
    "basic:2 chan:0",
    "basic:2 chan:1",
    "basic:2 chan:2",
    "basic:2 basic:17 union:2:00",
    "basic:2 basic:17 union:2:10",
    "univ:any tparam:1:P",
    "univ:any tparam:1:P",
    "univ:any tparam:1:P keep:5 univ:any tparam:1:Q load:5 param:1:x sig:1:0:0:0:0:2",
    "univ:any tparam:1:P univ:any tparam:1:Q keep:6 load:6 param:1:x sig:1:0:0:0:0:2",
    "basic:2 field:1:a:0 struct:1",
    "basic:2 field:1:b:0 struct:1",
    "basic:2 field:1:a:0 struct:1:x",
    "basic:2 field:1:a:0 struct:1:y",
    "basic:2 field:1:int:1 struct:1",
    "basic:2 field:1:int:0 struct:1",
    "basic:2 param:1:x basic:2 param:1:y sig:2:0:0:0:0:0",
    "basic:2 param:1:x basic:2 param:1: sig:1:1:0:0:0:0",
    "basic:2 slice param:1:x sig:1:0:1:0:0:0",
    "basic:2 slice param:1:x sig:1:0:0:0:0:0",
    "sig:0:0:0:0:0:0 func:1:M iface:1:0",
    "sig:0:0:0:0:0:0 func:1:N iface:1:0",
    "sig:0:0:0:0:0:0 func:1:M basic:2 basic:17 iface:1:2",
    "basic:2 basic:17 union:2:00 iface:0:1",
    "basic:2 basic:8 union:2:00 iface:0:1",
];

#[test]
fn type_arguments_that_differ_have_hashes_that_differ() {
    let (mut machine, generic) = generic("load:2 slice");
    let hashes: Vec<u64> = DIFFERENT
        .iter()
        .map(|program| hash(&mut machine, generic, program).unwrap())
        .collect();
    for (at, first) in hashes.iter().enumerate() {
        for (other, second) in hashes.iter().enumerate().skip(at + 1) {
            let (x, y) = (DIFFERENT[at], DIFFERENT[other]);
            assert_ne!(first, second, "{x} and {y}");
        }
    }
}

#[test]
fn a_type_inside_itself_has_no_hash() {
    let (mut machine, generic) = generic("load:2 slice");
    let strukt = made(&mut machine, "basic:2 field:1:f:0 struct:1");
    let Type::Struct(fields) = machine.node(strukt) else {
        panic!("no struct");
    };
    let [field] = *fields.fields.of(&machine.store.types.pools().objs) else {
        panic!("not one field");
    };
    let pointer = machine.store.types.push(Type::Pointer(strukt));
    machine.store.objects.get_mut(field).unwrap().typ = Some(pointer);
    let hash = instance_hash(&mut Compare::new(&machine.store), generic, &[strukt]);
    assert_eq!(hash, None);
    assert_eq!(
        instantiate(&mut machine.store, None, generic, &[strukt]),
        None
    );
}

#[test]
fn an_instance_that_is_found_again_makes_no_type() {
    let alias = "univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1";
    let function = "univ:any tparam:1:P keep:2 load:2 param:1:a sig:1:0:0:0:0:1";
    for program in [&format!("{GENERIC} load:2 slice setunder"), alias, function] {
        let mut machine = Machine::new();
        let orig = made(&mut machine, program);
        let ctxt = machine.ctxts[1];
        let int = [Basic::Int.id()];
        let first = instantiate(&mut machine.store, ctxt, orig, &int).unwrap();
        let before = (machine.store.types.len(), machine.store.objects.len());
        let second = instantiate(&mut machine.store, ctxt, orig, &int).unwrap();
        assert_eq!(first, second, "{program}");
        let after = (machine.store.types.len(), machine.store.objects.len());
        assert_eq!(before, after, "{program}");
    }
}

/// `G[G[..G[int]]]` with `depth` times `G`.
fn nested(machine: &mut Machine, generic: TypeId, depth: usize) -> TypeId {
    (0..depth).fold(Basic::Int.id(), |inner, _| {
        instantiate(&mut machine.store, None, generic, &[inner]).unwrap()
    })
}

#[test]
fn an_expansion_goes_a_hundred_deep_and_no_deeper() {
    // `G[T]` embeds `T`, and its type set, which Go computes when it
    // makes the interface, needs what is under `T`: each `G` is
    // expanded inside the one around it.
    let (mut machine, generic) = generic("load:2 iface:0:1");
    let deep = nested(&mut machine, generic, 100);
    assert!(expand(&mut machine.store, deep).is_some());
    assert!(!machine.store.instances.take_deep());
    let deeper = nested(&mut machine, generic, 101);
    assert_eq!(expand(&mut machine.store, deeper), None);
    assert!(machine.store.instances.take_deep());
    // What was too deep leaves nothing behind that counts.
    let again = nested(&mut machine, generic, 100);
    assert!(expand(&mut machine.store, again).is_some());
    let flat = nested(&mut machine, generic, 2);
    let under = settled(&mut machine.store, |store| under(store, flat));
    assert!(under.is_some());
}

#[test]
fn names_that_stand_for_each_other_are_followed_without_depth() {
    // The underlying type of `G[T]` is that of `T`: Go follows the
    // right-hand sides in a loop.
    let (mut machine, generic) = generic("load:2");
    let int = Some(Basic::Int.id());
    let deep = nested(&mut machine, generic, 300);
    assert_eq!(expand(&mut machine.store, deep), int);
    assert!(!machine.store.instances.take_deep());
    let flat = nested(&mut machine, generic, 2);
    assert_eq!(settled(&mut machine.store, |store| under(store, flat)), int);
}

#[test]
fn an_instance_that_cannot_be_expanded_is_not_tried_again() {
    let (mut machine, generic) = generic("load:2 slice field:1:a:0 niltype field:1:b:0 struct:2");
    let store = &mut machine.store;
    let made = instantiate(store, None, generic, &[Basic::Int.id()]).unwrap();
    assert_eq!(expand(store, made), None);
    assert!(instance_of(store, made).unwrap().failed);
    let before = store.types.len();
    assert_eq!(expand(store, made), None);
    assert_eq!(store.types.len(), before);
    assert_eq!(settled(store, |store| under(store, made)), None);
}

/// The type of the first field of the struct `strukt`, behind its
/// pointer.
fn pointed(machine: &Machine, strukt: TypeId) -> TypeId {
    let store = &machine.store;
    let Type::Struct(strukt) = store.types.get(strukt) else {
        panic!("no struct");
    };
    let [field] = *strukt.fields.of(&store.types.pools().objs) else {
        panic!("not one field");
    };
    let Some(Type::Pointer(elem)) = store
        .objects
        .get(field)
        .unwrap()
        .typ
        .map(|typ| store.types.get(typ))
    else {
        panic!("no pointer");
    };
    elem
}

#[test]
fn the_context_of_what_is_expanded_decides() {
    // G[P] is a struct with a *H[P], and H[Q] is []Q.
    let mut machine = Machine::new();
    let other = "tname:1:H niltype named keep:3 univ:any tparam:1:Q keep:4 load:3 load:4 \
                 settparams:1 load:4 slice setunder";
    let slices = made(&mut machine, other);
    let fields = "load:3 load:2 inst:1:0 pointer field:1:next:0 struct:1 setunder";
    let generic = made(&mut machine, &format!("{GENERIC} {fields}"));
    let int = [Basic::Int.id()];
    let [_, first, second, _] = machine.ctxts;
    let store = &mut machine.store;
    let outer = instantiate(store, first, generic, &int).unwrap();
    let strukt = expand(store, outer).unwrap();
    let inner = pointed(&machine, strukt);
    let store = &mut machine.store;
    let elsewhere = instantiate(store, second, slices, &int).unwrap();
    assert_ne!(inner, elsewhere);
    // Asked for while `outer` is expanded, the instance is the one that
    // the context of `outer` has, also when the other context has one.
    let found = instance(store, (slices, &int), Some(outer), second.unwrap());
    assert_eq!(found, Some(inner));
    assert_eq!(instantiate(store, second, slices, &int), Some(elsewhere));
}
