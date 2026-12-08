//! The lookup of fields and methods where the records do not reach: a
//! method that has no type yet, which only a checker makes, and what
//! is asked with a type that Go's functions do not take.

use gosyntax::ast::Pos;

use crate::{
    Basic, Lookup, ObjKind, Object, PkgId, Store, Type, TypeId, add_method, lookup_field_or_method,
    method_set, missing_method, new_named, new_package,
};

/// A store with the defined type `T` over `int`, which has a method `m`
/// without a type whose receiver is a pointer or not.
fn untyped_method(by_pointer: bool) -> (Store, PkgId, TypeId) {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "example.com/p", "p");
    let name = store.names.intern("T");
    let obj = Object::type_name(Pos::NONE, Some(pkg), name);
    let obj = store.objects.push(obj);
    let typ = new_named(&mut store, obj, Some(Basic::Int.id()), &[]).unwrap();
    let kind = ObjKind::Func {
        has_ptr_recv: by_pointer,
        origin: None,
    };
    let func = Object {
        kind,
        ..Object::func(Pos::NONE, Some(pkg), store.names.intern("m"))
    };
    let method = store.objects.push(func);
    assert!(add_method(&mut store, typ, method));
    (store, pkg, typ)
}

/// How many indices lead to the method `m` of `typ`, if it is found.
fn way_to_m(store: &Store, pkg: PkgId, typ: TypeId, addressable: bool) -> Result<usize, Lookup> {
    match lookup_field_or_method(store, typ, addressable, (Some(pkg), "m")) {
        Lookup::Found { index, .. } => Ok(index.as_slice().len()),
        other @ (Lookup::Ambiguous(_) | Lookup::NeedsPointer | Lookup::Missing) => Err(other),
    }
}

#[test]
fn a_method_without_a_type_remembers_that_its_receiver_is_a_pointer() {
    let (mut store, pkg, typ) = untyped_method(true);
    assert_eq!(way_to_m(&store, pkg, typ, false), Err(Lookup::NeedsPointer));
    assert_eq!(way_to_m(&store, pkg, typ, true), Ok(1));
    assert_eq!(method_set(&store, typ).selections().len(), 0);
    let pointer = store.types.push(Type::Pointer(typ));
    assert_eq!(way_to_m(&store, pkg, pointer, false), Ok(1));
    assert_eq!(method_set(&store, pointer).selections().len(), 1);
}

#[test]
fn a_method_without_a_type_and_without_a_pointer_is_of_the_value() {
    let (store, pkg, typ) = untyped_method(false);
    assert_eq!(way_to_m(&store, pkg, typ, false), Ok(1));
    let methods = method_set(&store, typ);
    assert_eq!(methods.selections().len(), 1);
    assert!(methods.lookup(&store, Some(pkg), "m").is_some());
    assert!(methods.lookup(&store, None, "m").is_none());
}

#[test]
fn what_is_no_interface_lacks_no_method() {
    let (store, _, typ) = untyped_method(false);
    assert_eq!(missing_method(&store, typ, Basic::Int.id(), true), None);
    assert_eq!(missing_method(&store, typ, typ, false), None);
}
