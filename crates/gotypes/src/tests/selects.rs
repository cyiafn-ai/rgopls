//! The lookup of fields and methods where the records do not reach: a
//! method that has no type yet, which only a checker makes, what is
//! asked with a type that Go's functions do not take, a name in other
//! letters and the text of a method expression.

use gosyntax::ast::Pos;

use crate::{
    Basic, List, Lookup, ObjKind, Object, PkgId, Qualifier, Selection, SelectionKind, Signature,
    Store, Type, TypeId, VarKind, add_method, lookup_any_case, lookup_field_or_method,
    lookup_selection, method_set, missing_method, new_named, new_package, pointer_method_set,
    selection_string,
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
fn the_method_set_of_a_pointer_is_found_without_the_pointer_type() {
    let (mut store, _, typ) = untyped_method(true);
    let alone = pointer_method_set(&store, typ);
    assert_eq!(alone.selections().len(), 1);
    assert_eq!(alone.selections().first().map(|s| s.recv), Some(typ));
    let pointer = store.types.push(Type::Pointer(typ));
    let objs = |set: &crate::MethodSet| set.selections().iter().map(|s| s.obj).collect::<Vec<_>>();
    assert_eq!(objs(&alone), objs(&method_set(&store, pointer)));
    // A pointer to an interface has no methods.
    let error = store.universe.error;
    assert_eq!(method_set(&store, error).selections().len(), 1);
    assert_eq!(pointer_method_set(&store, error).selections(), []);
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

/// The text of the method expression `T.m` in a store with the
/// defined type `T` over `int`, whose method `m` has a receiver named
/// `recv` and the parameters named `params`, each an `int`.
fn method_expr_text(recv: &str, params: &[&str]) -> Option<String> {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "example.com/p", "p");
    let obj = Object::type_name(Pos::NONE, Some(pkg), store.names.intern("T"));
    let obj = store.objects.push(obj);
    let typ = new_named(&mut store, obj, Some(Basic::Int.id()), &[])?;
    let var = |store: &mut Store, kind: VarKind, name: &str, typ: TypeId| {
        let var = Object::var(kind, Pos::NONE, Some(pkg), store.names.intern(name));
        store.objects.push(Object {
            typ: Some(typ),
            ..var
        })
    };
    let recv = var(&mut store, VarKind::Recv, recv, typ);
    let params: Vec<_> = params
        .iter()
        .map(|name| var(&mut store, VarKind::Param, name, Basic::Int.id()))
        .collect();
    let signature = Signature {
        recv: Some(recv),
        params: store.types.tuple(&params),
        results: None,
        tparams: List::EMPTY,
        rparams: List::EMPTY,
        scope: None,
        variadic: false,
    };
    let func = Object {
        typ: Some(store.types.push_signature(signature)),
        ..Object::func(Pos::NONE, Some(pkg), store.names.intern("m"))
    };
    let method = store.objects.push(func);
    assert!(add_method(&mut store, typ, method));
    let value = lookup_selection(&store, typ, false, (Some(pkg), "m"))?;
    let expr = Selection {
        kind: SelectionKind::MethodExpr,
        ..value
    };
    selection_string(&store, &expr, Qualifier::RelativeTo(pkg))
}

#[test]
fn a_method_expression_has_the_receiver_for_its_first_parameter() {
    // What Go 1.27's `SelectionString` gives for `T.m` after
    // `func (t T) m(x int)`, `func (T) m()`, `func (_ T) m(x int)` and
    // `func (t T) m()`.
    let text = |recv, params: &[&str]| method_expr_text(recv, params).unwrap();
    assert_eq!(text("t", &["x"]), "method expr (T) m(t T, x int)");
    assert_eq!(text("", &[]), "method expr (T) m(T)");
    assert_eq!(text("_", &["x"]), "method expr (T) m(_ T, x int)");
    assert_eq!(text("t", &[]), "method expr (T) m(t T)");
}

#[test]
fn a_name_in_other_letters_is_found_only_when_any_case_is_asked() {
    let (store, pkg, typ) = untyped_method(false);
    let exact = lookup_field_or_method(&store, typ, false, (Some(pkg), "M"));
    assert_eq!(exact, Lookup::Missing);
    let found = |name| {
        matches!(
            lookup_any_case(&store, typ, false, name),
            Lookup::Found { .. }
        )
    };
    assert!(found("M"));
    assert!(found("m"));
    assert!(!found("n"));
}
