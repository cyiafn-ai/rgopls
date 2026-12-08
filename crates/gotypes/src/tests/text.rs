//! Tests of the text of types that Go's API cannot make, and of the
//! arenas.

use std::collections::HashSet;

use gosyntax::ast::Pos;

use crate::names::start;
use crate::{
    Basic, Names, ObjId, Object, Qualifier, Signature, Store, Type, TypeId, add_method, new_named,
    new_package, new_signature, new_struct, type_string,
};

/// The text of `typ` with full paths.
fn text(store: &Store, typ: TypeId) -> String {
    type_string(store, Some(typ), Qualifier::Path)
}

/// `depth` pointers around `base`: the innermost and the outermost, which
/// are both `base` when there is none.
fn pointers(store: &mut Store, base: TypeId, depth: usize) -> [TypeId; 2] {
    let mut ends = [base; 2];
    for at in 0..depth {
        let [innermost, outermost] = ends;
        let pointer = store.types.push(Type::Pointer(outermost));
        ends = [if at == 0 { pointer } else { innermost }, pointer];
    }
    ends
}

#[test]
fn a_type_nested_deeper_than_the_stack_is_written() {
    let mut store = Store::new();
    let [_, outermost] = pointers(&mut store, Basic::Int.id(), 100_000);
    let written = text(&store, outermost);
    assert_eq!(written.len(), 100_003);
    assert!(written.starts_with("***"));
    assert!(written.ends_with("*int"));
}

#[test]
fn a_type_inside_itself_is_a_cycle_at_any_depth() {
    for depth in [1, 2, 31, 32, 33, 34, 80] {
        let mut store = Store::new();
        let [innermost, outermost] = pointers(&mut store, Basic::Int.id(), depth);
        store.types.set(innermost, Type::Slice(outermost));
        let kind = if depth == 1 { "Slice" } else { "Pointer" };
        let stars = "*".repeat(depth - 1);
        assert_eq!(
            text(&store, outermost),
            format!("{stars}[]<cycle to *{kind}>"),
            "depth {depth}"
        );
    }
}

#[test]
fn a_type_inside_any_type_around_it_is_a_cycle() {
    const DEPTH: usize = 45;
    for target in 0..DEPTH {
        let mut store = Store::new();
        // The pointers from the innermost outwards.
        let mut chain = Vec::new();
        let mut inner = Basic::Int.id();
        for _ in 0..DEPTH {
            inner = store.types.push(Type::Pointer(inner));
            chain.push(inner);
        }
        let [innermost, .., outermost] = *chain.as_slice() else {
            panic!("no pointers");
        };
        store.types.set(innermost, Type::Slice(chain[target]));
        let kind = if target == 0 { "Slice" } else { "Pointer" };
        let stars = "*".repeat(DEPTH - 1);
        assert_eq!(
            text(&store, outermost),
            format!("{stars}[]<cycle to *{kind}>"),
            "the type {target} from the inside"
        );
    }
}

#[test]
fn a_type_that_was_left_is_no_cycle_when_it_comes_again_deeper() {
    for depth in 26..38 {
        let mut store = Store::new();
        let pkg = Some(new_package(&mut store, "p", "p"));
        let shared = store.types.push(Type::Slice(Basic::Int.id()));
        let deeper = store.types.push(Type::Pointer(shared));
        let fields = [("a", shared), ("b", deeper), ("c", shared)].map(|(name, typ)| {
            let name = store.names.intern(name);
            let field = Object::field(Pos::NONE, pkg, name, false).of(Some(typ));
            store.objects.push(field)
        });
        let three = new_struct(&mut store, &fields, &[]).unwrap();
        let [_, outermost] = pointers(&mut store, three, depth);
        let stars = "*".repeat(depth);
        assert_eq!(
            text(&store, outermost),
            format!("{stars}struct{{a []int; b *[]int; c []int}}"),
            "depth {depth}"
        );
    }
}

#[test]
fn types_that_go_cannot_make_have_a_text() {
    let mut store = Store::new();
    let empty = store.types.union(&[]);
    assert_eq!(text(&store, empty), "<empty union>");
    let plain = new_signature(&mut store, Signature::EMPTY, &[], &[]).unwrap();
    assert_eq!(text(&store, plain), "func()");
    assert_eq!(type_string(&store, None, Qualifier::Path), "<nil>");
}

#[test]
fn a_type_that_is_there_twice_is_no_cycle() {
    for depth in [0, 30, 31, 32, 33, 60] {
        let mut store = Store::new();
        let pkg = Some(new_package(&mut store, "p", "p"));
        let shared = store.types.push(Type::Slice(Basic::Int.id()));
        let fields = ["a", "b"].map(|name| {
            let name = store.names.intern(name);
            let field = Object::field(Pos::NONE, pkg, name, false).of(Some(shared));
            store.objects.push(field)
        });
        let pair = new_struct(&mut store, &fields, &[]).unwrap();
        let [_, outermost] = pointers(&mut store, pair, depth);
        let stars = "*".repeat(depth);
        assert_eq!(
            text(&store, outermost),
            format!("{stars}struct{{a []int; b []int}}"),
            "depth {depth}"
        );
    }
}

#[test]
fn many_names_are_each_found_again() {
    let mut names = Names::new();
    let texts: Vec<String> = (0..5000).map(|number| format!("name{number}")).collect();
    let made: Vec<_> = texts.iter().map(|text| names.intern(text)).collect();
    assert_eq!(names.len(), 5002);
    for (text, &name) in texts.iter().zip(&made) {
        assert_eq!(names.get(name), text);
        assert_eq!(names.find(text), Some(name));
        assert_eq!(names.intern(text), name);
    }
    assert_eq!(names.find("name5000"), None);
    assert_eq!(names.get(crate::Name::BLANK), "_");
    assert_eq!(names.get(crate::Name::EMPTY), "");
    assert_eq!(names.len(), 5002);
    assert!(!names.is_empty());
}

/// Makes a name of a number.
type Shape = fn(usize) -> String;

#[test]
fn names_that_differ_little_start_at_different_places() {
    let shapes: [Shape; 6] = [
        |number| format!("name{number}"),
        |number| format!("{number}"),
        |number| format!("{number}name"),
        |number| format!("x{number}y"),
        |number| format!("aLongerNameOfAVariable{number}"),
        |number| format!("{number:04}aLongerNameOfAVariable"),
    ];
    for (at, shape) in shapes.into_iter().enumerate() {
        let places: HashSet<usize> = (0..2048)
            .map(|number| start(&shape(number)) & 4095)
            .collect();
        // 2,048 names that start at random take about 1,612 of 4,096
        // places. Names that crowd into few places make every search long.
        assert!(places.len() > 1500, "shape {at}: {} places", places.len());
    }
}

/// The names of the methods of the defined type `named`.
fn methods(store: &Store, named: TypeId) -> String {
    let Type::Named(at) = store.types.get(named) else {
        return String::new();
    };
    let list = store.types.named(at).unwrap().methods;
    let all: Vec<&str> = list
        .of(&store.types.pools().objs)
        .iter()
        .map(|&method| crate::name(store, method))
        .collect();
    all.join(" ")
}

#[test]
fn methods_added_in_turn_to_two_types_stay_apart() {
    let mut store = Store::new();
    let pkg = Some(new_package(&mut store, "p", "p"));
    let named = |store: &mut Store, name: &str| {
        let name = store.names.intern(name);
        let obj = store.objects.push(Object::type_name(Pos::NONE, pkg, name));
        new_named(store, obj, Some(Basic::Int.id()), &[]).unwrap()
    };
    let (first, second) = (named(&mut store, "A"), named(&mut store, "B"));
    let method = |store: &mut Store, name: &str| -> ObjId {
        let name = store.names.intern(name);
        store.objects.push(Object::func(Pos::NONE, pkg, name))
    };
    for name in ["a", "b", "c", "d"] {
        let (one, two) = (
            method(&mut store, name),
            method(&mut store, &name.repeat(2)),
        );
        assert!(add_method(&mut store, first, one));
        assert!(add_method(&mut store, second, two));
    }
    assert_eq!(methods(&store, first), "a b c d");
    assert_eq!(methods(&store, second), "aa bb cc dd");
}
