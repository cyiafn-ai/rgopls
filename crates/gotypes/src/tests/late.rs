//! Types that a checker declares before it reads their right-hand
//! sides: what is kept from the first question on, and the questions
//! that Go does not come back from.

use gosyntax::ast::Pos;

use crate::{
    Basic, Object, Store, Type, TypeId, declare_alias, declare_named, identical, new_named,
    resolve_alias, resolve_under, set_rhs, settle_declared, unalias, under,
};

/// The object of a type name.
fn type_name(store: &mut Store, text: &str) -> crate::ObjId {
    let name = store.names.intern(text);
    store.objects.push(Object::type_name(Pos::NONE, None, name))
}

/// A defined type of a checker, with the right-hand side `rhs` if one
/// is given.
fn defined(store: &mut Store, text: &str, rhs: Option<TypeId>) -> TypeId {
    let obj = type_name(store, text);
    let typ = declare_named(store, obj);
    if let Some(rhs) = rhs {
        set_rhs(store, typ, rhs);
    }
    typ
}

/// An alias of a checker for `rhs`.
fn alias(store: &mut Store, text: &str, rhs: TypeId) -> TypeId {
    let obj = type_name(store, text);
    let typ = declare_alias(store, obj);
    set_rhs(store, typ, rhs);
    typ
}

/// `[]int`.
fn ints(store: &mut Store) -> TypeId {
    store.types.push(Type::Slice(Basic::Int.id()))
}

const INVALID: Option<TypeId> = Some(Basic::Invalid.id());

#[test]
fn every_type_on_the_way_keeps_what_was_found_under_it() {
    let mut store = Store::new();
    let ints = ints(&mut store);
    let t = defined(&mut store, "T", Some(ints));
    let u = defined(&mut store, "U", Some(t));
    assert_eq!(under(&store, u), Some(ints));
    // What Go's checker does to a type that is inside itself.
    set_rhs(&mut store, t, Basic::Invalid.id());
    set_rhs(&mut store, u, Basic::Invalid.id());
    assert_eq!(under(&store, t), Some(ints));
    assert_eq!(under(&store, u), Some(ints));
    settle_declared(&mut store, t);
    let Type::Named(at) = store.types.get(t) else {
        panic!("no defined type");
    };
    assert_eq!(store.types.named(at).unwrap().underlying, Some(ints));
    assert!(!store.types.stuck());
}

#[test]
fn a_type_that_nobody_asked_follows_its_right_hand_side() {
    let mut store = Store::new();
    let ints = ints(&mut store);
    let t = defined(&mut store, "T", Some(ints));
    let a = alias(&mut store, "A", ints);
    set_rhs(&mut store, t, Basic::Invalid.id());
    set_rhs(&mut store, a, Basic::Invalid.id());
    assert_eq!(under(&store, t), INVALID);
    assert_eq!(Some(unalias(&store, a)), INVALID);
    settle_declared(&mut store, a);
    let Type::Alias(at) = store.types.get(a) else {
        panic!("no alias");
    };
    assert_eq!(store.types.alias(at).unwrap().actual, INVALID);
}

#[test]
fn asking_for_nothing_but_the_keeping_keeps() {
    let mut store = Store::new();
    let ints = ints(&mut store);
    let t = defined(&mut store, "T", Some(ints));
    let a = alias(&mut store, "A", t);
    let b = alias(&mut store, "B", a);
    resolve_alias(&store, b);
    // Through the alias to the defined type behind it.
    resolve_under(&store, a);
    for typ in [t, a, b] {
        set_rhs(&mut store, typ, Basic::Invalid.id());
    }
    assert_eq!(unalias(&store, b), t);
    assert_eq!(under(&store, t), Some(ints));
    // Who asks what is under an alias asks what it stands for.
    assert_eq!(unalias(&store, a), t);
    // A type that is no name has nothing to keep.
    resolve_alias(&store, ints);
    resolve_under(&store, ints);
    assert!(!store.types.stuck());
}

#[test]
fn a_type_without_a_right_hand_side_has_nothing_under_it() {
    let mut store = Store::new();
    let t = defined(&mut store, "T", None);
    let u = defined(&mut store, "U", Some(t));
    assert!(!store.types.stuck());
    assert_eq!(under(&store, u), None);
    assert!(store.types.stuck());
    // It is asked again when the right-hand side is there.
    set_rhs(&mut store, t, Basic::Int.id());
    assert_eq!(under(&store, u), Some(Basic::Int.id()));
}

#[test]
fn a_type_of_a_constructor_without_an_underlying_type_is_not_stuck() {
    let mut store = Store::new();
    let obj = type_name(&mut store, "T");
    let t = new_named(&mut store, obj, None, &[]).unwrap();
    assert_eq!(under(&store, t), None);
    assert!(!store.types.stuck());
}

#[test]
fn names_in_a_ring_have_nothing_under_them() {
    let mut store = Store::new();
    let t = defined(&mut store, "T", None);
    let u = defined(&mut store, "U", Some(t));
    let a = alias(&mut store, "A", u);
    set_rhs(&mut store, t, a);
    assert!(!store.types.stuck());
    assert_eq!(under(&store, t), None);
    assert!(store.types.stuck());
}

#[test]
fn an_alias_that_is_not_read_to_its_end_has_nothing_under_it() {
    let mut store = Store::new();
    let obj = type_name(&mut store, "A");
    let a = declare_alias(&mut store, obj);
    assert_eq!(unalias(&store, a), a);
    assert!(!store.types.stuck());
    assert_eq!(under(&store, a), None);
    assert!(store.types.stuck());
}

#[test]
fn a_defined_type_behind_an_unread_alias_is_stuck() {
    let mut store = Store::new();
    let obj = type_name(&mut store, "A");
    let a = declare_alias(&mut store, obj);
    let t = defined(&mut store, "T", Some(a));
    assert_eq!(under(&store, t), None);
    assert!(store.types.stuck());
}

#[test]
fn two_unread_aliases_are_identical_and_one_is_identical_to_nothing_else() {
    let mut store = Store::new();
    let obj = type_name(&mut store, "A");
    let a = declare_alias(&mut store, obj);
    let obj = type_name(&mut store, "B");
    let b = declare_alias(&mut store, obj);
    let (to_a, to_b) = (Type::Pointer(a), Type::Pointer(b));
    let (to_a, to_b) = (store.types.push(to_a), store.types.push(to_b));
    assert!(identical(&store, a, b));
    assert!(identical(&store, to_a, to_b));
    let int = Basic::Int.id();
    assert!(!identical(&store, a, int));
    assert!(!identical(&store, int, b));
    let t = defined(&mut store, "T", Some(int));
    assert!(!identical(&store, a, t));
    assert!(!identical(&store, t, a));
    assert!(!store.types.stuck());
}
