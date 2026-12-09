//! What the records do not reach: what a store, a package, a scope and
//! an object start with, an id of another store, and lists in a pool.

use goconstant::{make_int64, make_unknown};
use gosyntax::ast::Pos;

use crate::{
    Basic, Info, List, Name, Names, ObjId, ObjKind, Object, Objects, Packages, Qualifier, ScopeId,
    Signature, Store, Type, TypeId, add_method, append, extend, insert, is_alias, name, new_named,
    new_package, new_scope, new_signature, object_string, path, set_type_params, set_underlying,
    under,
};

/// Go's position `number`.
const fn at(number: u32) -> Pos {
    Pos::NONE.plus(number)
}

#[test]
fn a_store_starts_with_the_universe_and_package_unsafe() {
    let store = Store::new();
    assert!(!store.names.is_empty());
    assert!(!store.types.is_empty());
    assert!(!store.objects.is_empty());
    assert!(!store.packages.is_empty());
    assert!(!store.is_full());
    assert!(!Names::new().is_empty());
    assert!(Objects::default().is_empty());
    assert!(Packages::default().is_empty());
    let unsafe_pkg = store.packages.get(store.universe.unsafe_pkg).unwrap();
    assert_eq!(path(&store, store.universe.unsafe_pkg), "unsafe");
    assert!(unsafe_pkg.complete);
    assert!(!unsafe_pkg.fake);
}

#[test]
fn a_new_package_is_not_complete_and_imports_nothing() {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "example.com/p", "p");
    let package = store.packages.get(pkg).unwrap();
    assert!(!package.complete);
    assert!(!package.fake);
    assert_eq!(*package.imports, []);
    assert_eq!(package.go_version, Name::EMPTY);
    let scope = store.scopes.get(package.scope).unwrap();
    assert_eq!(scope.parent(), Some(store.universe.scope));
    assert!(scope.is_empty());
    assert_eq!(store.scopes.children(store.universe.scope).count(), 0);
}

#[test]
fn a_new_object_starts_as_go_makes_it() {
    let label = Object::label(Pos::NONE, None, Name::BLANK);
    assert_eq!(label.kind, ObjKind::Label { used: false });
    assert_eq!(label.order, 0);
    assert_eq!(label.parent, None);
    let func = Object::func(Pos::NONE, None, Name::BLANK);
    let plain = ObjKind::Func {
        has_ptr_recv: false,
        origin: None,
    };
    assert_eq!(func.kind, plain);
    assert_eq!(func.typ, None);
}

#[test]
fn only_a_scope_that_is_marked_is_the_scope_of_a_function() {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "p", "p");
    let outer = store.packages.get(pkg).unwrap().scope;
    let body = new_scope(&mut store, Some(outer), [at(10), at(20)]);
    let is_func = |store: &Store, scope| store.scopes.get(scope).unwrap().is_func();
    assert!(!is_func(&store, body));
    store.scopes.set_func(body);
    assert!(is_func(&store, body));
    assert!(!is_func(&store, outer));
}

/// A store that has more of everything than a new one, and the last of
/// each.
struct Bigger {
    /// The store.
    store: Store,
    /// A scope from position 10 to 20.
    scope: ScopeId,
    /// The name `T`.
    text: Name,
    /// A type name `T`, declared in the scope.
    obj: ObjId,
    /// The defined type of the type name.
    typ: TypeId,
}

/// Makes a [`Bigger`].
fn bigger() -> Bigger {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "p", "p");
    let outer = store.packages.get(pkg).unwrap().scope;
    let scope = new_scope(&mut store, Some(outer), [at(10), at(20)]);
    let text = store.names.intern("T");
    let mut defined = None;
    for _ in 0..3 {
        let obj = store
            .objects
            .push(Object::type_name(at(12), Some(pkg), text));
        let typ = new_named(&mut store, obj, Some(Basic::Int.id()), &[]).unwrap();
        defined = Some((obj, typ));
    }
    let (obj, typ) = defined.unwrap();
    assert_eq!(insert(&mut store, scope, obj), None);
    Bigger {
        store,
        scope,
        text,
        obj,
        typ,
    }
}

#[test]
fn a_scope_and_an_object_of_another_store_are_nothing() {
    let Bigger {
        store: big,
        scope,
        text,
        obj,
        ..
    } = bigger();
    assert!(big.scopes.contains(scope, at(15)));
    assert_eq!(name(&big, obj), "T");
    let small = Store::new();
    assert_eq!(small.scopes.len(scope), 0);
    assert_eq!(small.scopes.objects(scope).count(), 0);
    assert_eq!(small.scopes.children(scope).count(), 0);
    assert!(!small.scopes.contains(scope, at(15)));
    assert_eq!(small.scopes.lookup(scope, text), None);
    assert!(!is_alias(&small, obj));
    assert_eq!(name(&small, obj), "");
    assert_eq!(object_string(&small, obj, Qualifier::Path), "");
}

#[test]
fn a_defined_type_that_is_not_in_its_table_is_not_changed() {
    let Bigger {
        store: big, typ, ..
    } = bigger();
    let mut small = Store::new();
    let dangling = small.types.push(big.types.get(typ));
    let method = small
        .objects
        .push(Object::func(Pos::NONE, None, Name::BLANK));
    assert!(!set_underlying(&mut small, dangling, Basic::Int.id()));
    assert!(!add_method(&mut small, dangling, method));
    assert_eq!(under(&small, dangling), None);
}

#[test]
fn only_a_declared_type_takes_type_parameters() {
    let mut store = Store::new();
    assert!(!set_type_params(&mut store, Basic::Int.id(), &[]));
    let slice = store.types.push(Type::Slice(Basic::Int.id()));
    assert!(!set_type_params(&mut store, slice, &[]));
}

#[test]
fn a_method_of_a_package_with_the_same_path_is_added() {
    let mut store = Store::new();
    let [p, q] = ["p", "q"].map(|name| Some(new_package(&mut store, "example.com/p", name)));
    let other = Some(new_package(&mut store, "example.com/q", "q"));
    let text = store.names.intern("T");
    let obj = store.objects.push(Object::type_name(Pos::NONE, p, text));
    let typ = new_named(&mut store, obj, Some(Basic::Int.id()), &[]).unwrap();
    let sig = new_signature(&mut store, Signature::EMPTY, &[], &[]);
    let method = |store: &mut Store, pkg, text| {
        let name = store.names.intern(text);
        store
            .objects
            .push(Object::func(Pos::NONE, pkg, name).of(sig))
    };
    let (same, far) = (method(&mut store, q, "m"), method(&mut store, other, "n"));
    assert!(add_method(&mut store, typ, same));
    assert!(!add_method(&mut store, typ, far));
    let Type::Named(at) = store.types.get(typ) else {
        panic!("no defined type");
    };
    let methods = store.types.named(at).unwrap().methods;
    assert_eq!(methods.of(&store.types.pools().objs), [same]);
}

#[test]
fn a_list_at_the_end_of_its_pool_grows_in_place() {
    let mut pool: Vec<u8> = Vec::new();
    let first = append(&mut pool, &[1, 2]);
    let second = append(&mut pool, &[3]);
    let second = extend(&mut pool, second, 4);
    assert_eq!(pool, [1, 2, 3, 4]);
    assert_eq!(second.of(&pool), [3, 4]);
    let first = extend(&mut pool, first, 5);
    assert_eq!(pool, [1, 2, 3, 4, 1, 2, 5]);
    assert_eq!(first.of(&pool), [1, 2, 5]);
    let alone = extend(&mut pool, List::EMPTY, 6);
    assert_eq!(alone.of(&pool), [6]);
    assert_eq!(pool.len(), 8);
    let mut fresh: Vec<u8> = Vec::new();
    assert_eq!(extend(&mut fresh, List::EMPTY, 7).of(&fresh), [7]);
}

#[test]
fn two_lists_are_equal_when_they_are_the_same_run() {
    let list = List::<u8>::new(1, 2);
    assert_eq!(list, List::new(1, 2));
    assert_ne!(list, List::new(1, 3));
    assert_ne!(list, List::new(2, 2));
}

#[test]
fn a_constant_takes_its_value_after_it_is_made() {
    let mut store = Store::new();
    let name = store.names.intern("c");
    let object = Object::type_name(Pos::NONE, None, name);
    let constant = store.objects.push_const(object, make_unknown());
    let plain = store.objects.push(object);
    assert_eq!(
        store.objects.value(constant).unwrap().exact_string(),
        "unknown"
    );
    store.objects.set_value(constant, make_int64(7));
    store.objects.set_value(plain, make_int64(8));
    assert_eq!(store.objects.value(constant).unwrap().exact_string(), "7");
    assert!(store.objects.value(plain).is_none());
}

#[test]
fn the_flags_of_two_kinds_of_basic_type_join() {
    let either = Info::STRING.or(Info::BOOLEAN);
    assert_eq!(either.bits(), Info::STRING.bits() | Info::BOOLEAN.bits());
    assert!(Basic::Bool.info().any(either));
    assert!(Basic::UntypedString.info().any(either));
    assert!(!Basic::Int.info().any(either));
}
