//! What a checker of source tells the computation of a type set and
//! hears from it: `Watch`, and an interface that is filled after it
//! was made.

use gosyntax::ast::Pos;

use crate::{
    Basic, Found, Interface, ObjId, Object, Signature, Store, Type, TypeId, fill_interface,
    settle_type_set, type_set,
};

/// A method `name` without parameters.
fn method(store: &mut Store, name: &str) -> ObjId {
    let typ = store.types.push_signature(Signature::EMPTY);
    let name = store.names.intern(name);
    let method = Object::func(Pos::NONE, None, name).of(Some(typ));
    store.objects.push(method)
}

/// An interface that is made empty and then gets the methods named
/// `names` and the embedded types `embeddeds`, as a checker makes one.
fn filled(store: &mut Store, names: &[&str], embeddeds: &[TypeId]) -> TypeId {
    let interface = store.types.push_interface(Interface::EMPTY);
    let mut methods: Vec<ObjId> = names.iter().map(|name| method(store, name)).collect();
    fill_interface(store, interface, &mut methods, embeddeds);
    interface
}

/// How many methods the type set of `interface` has, and how many
/// terms: `usize::MAX` terms for the set of every type.
fn sizes(store: &Store, interface: TypeId) -> Option<[usize; 2]> {
    let set = type_set(store, interface)?;
    let terms = if set.terms.is_all() {
        usize::MAX
    } else {
        set.terms.terms().len()
    };
    Some([set.methods.len(), terms])
}

#[test]
fn nothing_is_noted_while_no_checker_reads() {
    let mut store = Store::new();
    let twice = filled(&mut store, &["m", "m"], &[Basic::Int.id()]);
    assert_eq!(sizes(&store, twice), Some([1, 1]));
    assert!(!store.types.watch().is_on());
    assert!(!store.types.watch().has_found());
    assert_eq!(store.types.watch().take(), []);
}

#[test]
fn a_method_twice_is_noted_and_taken_once() {
    let mut store = Store::new();
    let inner = filled(&mut store, &["m"], &[]);
    let outer = filled(&mut store, &["n", "m", "n"], &[inner]);
    store.types.watch().read(Some(true));
    settle_type_set(&store, outer);
    assert!(store.types.watch().has_found());
    let found = store.types.watch().take();
    let froms: Vec<_> = found
        .iter()
        .map(|found| match *found {
            Found::Twice {
                from, other_from, ..
            } => Some((from, other_from)),
            Found::Early { .. } | Found::Long { .. } => None,
        })
        .collect();
    assert_eq!(froms, [Some((None, None)), Some((Some(0), None))]);
    assert!(!store.types.watch().has_found());
    assert_eq!(store.types.watch().take(), []);
    assert_eq!(sizes(&store, outer), Some([2, usize::MAX]));
}

#[test]
fn an_element_that_is_no_interface_is_left_out_before_go1_18() {
    let mut store = Store::new();
    let early = filled(&mut store, &[], &[Basic::Int.id()]);
    let late = filled(&mut store, &[], &[Basic::Int.id()]);
    store.types.watch().read(Some(false));
    assert!(store.types.watch().is_early());
    assert_eq!(sizes(&store, early), Some([0, usize::MAX]));
    let Type::Interface(interface) = store.types.get(early) else {
        panic!("no interface");
    };
    let left_out = Found::Early {
        interface,
        element: 0,
    };
    assert_eq!(store.types.watch().take(), [left_out]);
    store.types.watch().read(Some(true));
    assert!(!store.types.watch().is_early());
    assert_eq!(sizes(&store, late), Some([0, 1]));
    assert_eq!(store.types.watch().take(), []);
    store.types.watch().read(None);
    assert!(!store.types.watch().is_on());
}
