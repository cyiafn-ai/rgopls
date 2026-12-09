//! Identity and the predicates where the records do not reach: function
//! types read under a substitution, interfaces inside themselves, names
//! with a dot, and what Go's types cannot be asked.

use gosyntax::ast::Pos;

use crate::compare::{Compare, Env, In};
use crate::identical::same;
use crate::{
    Basic, List, ObjId, Object, Signature, Store, Type, TypeId, VarKind, comparable, identical,
    new_interface, new_package, new_signature, new_struct, new_type_param, same_id, set_constraint,
};

/// A parameter of type `typ`.
fn param(store: &mut Store, typ: Option<TypeId>) -> ObjId {
    let var = Object::var(VarKind::Param, Pos::NONE, None, store.names.intern("v"));
    store.objects.push(var.of(typ))
}

/// A type parameter `text` over `any`.
fn tparam(store: &mut Store, text: &str) -> TypeId {
    let name = store.names.intern(text);
    let obj = store.objects.push(Object::type_name(Pos::NONE, None, name));
    let any = Some(store.universe.empty_interface);
    new_type_param(store, obj, any).unwrap()
}

/// The function type of these parameters and type parameters.
fn function(store: &mut Store, params: &[TypeId], tparams: &[TypeId]) -> TypeId {
    let vars: Vec<ObjId> = params.iter().map(|&typ| param(store, Some(typ))).collect();
    let signature = Signature {
        params: store.types.tuple(&vars),
        ..Signature::EMPTY
    };
    new_signature(store, signature, &[], tparams).unwrap()
}

/// The type parameters of a function type.
fn tparams_of(store: &Store, function: TypeId) -> List<TypeId> {
    let Type::Signature(at) = store.types.get(function) else {
        panic!("no function type");
    };
    store.types.signature(at).tparams
}

/// A store with `func[P any]()` and `func[Q any]()`, and `Q`.
fn outer() -> (Store, [TypeId; 2], TypeId) {
    let mut store = Store::new();
    let (p, q) = (tparam(&mut store, "P"), tparam(&mut store, "Q"));
    let functions = [p, q].map(|param| function(&mut store, &[], &[param]));
    (store, functions, q)
}

/// Whether `x` and `y` are identical where both are read as the second
/// of the two function types is when the two are compared.
fn same_inside(store: &Store, outer: [TypeId; 2], x: TypeId, y: TypeId) -> bool {
    let mut cx = Compare::new(store);
    let [first, second] = outer.map(|function| (Env::NONE, tparams_of(store, function)));
    let (_, env) = cx.bind(first, second);
    assert_ne!(env, Env::NONE);
    same(&mut cx, Some(In { typ: x, env }), Some(In { typ: y, env }))
}

#[test]
fn function_types_under_a_substitution_get_the_same_new_type_parameters() {
    let (mut store, outer, q) = outer();
    let a = tparam(&mut store, "A");
    let first = function(&mut store, &[a, q], &[a]);
    let b = tparam(&mut store, "B");
    let second = function(&mut store, &[b, q], &[b]);
    let c = tparam(&mut store, "C");
    let swapped = function(&mut store, &[q, c], &[c]);
    assert!(same_inside(&store, outer, first, second));
    assert!(!same_inside(&store, outer, first, swapped));
    assert!(!same_inside(&store, outer, swapped, first));
}

#[test]
fn new_type_parameters_are_told_apart_by_their_place() {
    let (mut store, outer, _) = outer();
    let pair = |store: &mut Store, swapped: bool| {
        let (one, two) = (tparam(store, "A"), tparam(store, "B"));
        let params = if swapped { [two, one] } else { [one, two] };
        function(store, &params, &[one, two])
    };
    let first = pair(&mut store, false);
    let second = pair(&mut store, true);
    let third = pair(&mut store, false);
    assert!(!same_inside(&store, outer, first, second));
    assert!(same_inside(&store, outer, first, third));
}

#[test]
fn new_type_parameters_are_told_apart_by_their_function_type() {
    let (mut store, outer, _) = outer();
    let [a, b, c, d] = ["A", "B", "C", "D"].map(|text| tparam(&mut store, text));
    // func[A any](func[C any](C, A)) and func[B any](func[D any](B, D)).
    let inner = function(&mut store, &[c, a], &[c]);
    let first = function(&mut store, &[inner], &[a]);
    let inner = function(&mut store, &[b, d], &[d]);
    let second = function(&mut store, &[inner], &[b]);
    assert!(!same_inside(&store, outer, first, second));
}

/// The interface of one method `m` and the result of `m`, which has no
/// type yet.
fn with_method(store: &mut Store) -> (TypeId, ObjId) {
    let result = param(store, None);
    let signature = Signature {
        results: store.types.tuple(&[result]),
        ..Signature::EMPTY
    };
    let signature = new_signature(store, signature, &[], &[]);
    let method = Object::func(Pos::NONE, None, store.names.intern("m"));
    let method = store.objects.push(method.of(signature));
    (new_interface(store, &[method], &[]).unwrap(), result)
}

/// Interfaces of one method `m`, where the method of each returns the
/// interface at the place `returns` names, or `int` past the last.
fn interfaces(store: &mut Store, returns: &[usize]) -> Vec<TypeId> {
    let made: Vec<(TypeId, ObjId)> = returns.iter().map(|_| with_method(store)).collect();
    for (&(_, result), &to) in made.iter().zip(returns) {
        let typ = made
            .get(to)
            .map_or(Basic::Int.id(), |&(interface, _)| interface);
        store.objects.get_mut(result).unwrap().typ = Some(typ);
    }
    made.iter().map(|&(interface, _)| interface).collect()
}

#[test]
fn interfaces_inside_themselves_are_identical() {
    let mut store = Store::new();
    let made = interfaces(&mut store, &[0, 1]);
    assert!(identical(&store, made[0], made[1]));
    assert!(identical(&store, made[1], made[0]));
}

#[test]
fn interfaces_inside_each_other_are_identical() {
    let mut store = Store::new();
    let made = interfaces(&mut store, &[1, 0]);
    assert!(identical(&store, made[0], made[1]));
}

#[test]
fn an_interface_inside_itself_is_not_one_that_ends() {
    let mut store = Store::new();
    // The first returns itself. The others return the next, and the last
    // returns `int`.
    let made = interfaces(&mut store, &[0, 2, 3, 4]);
    assert!(!identical(&store, made[0], made[1]));
    assert!(!identical(&store, made[1], made[0]));
}

#[test]
fn an_interface_met_on_the_other_side_alone_does_not_end_the_comparison() {
    let mut store = Store::new();
    // The first returns the third, the second the first, and the third
    // returns `int`.
    let made = interfaces(&mut store, &[2, 0, 3]);
    assert!(!identical(&store, made[0], made[1]));
}

/// A function `text` of the package with this path, or of none.
fn func(store: &mut Store, path: Option<&str>, text: &str) -> ObjId {
    let pkg = path.map(|path| new_package(store, path, "p"));
    let name = store.names.intern(text);
    store.objects.push(Object::func(Pos::NONE, pkg, name))
}

#[test]
fn objects_with_a_dot_in_the_name_are_compared_by_the_text_of_the_id() {
    let mut store = Store::new();
    // Both ids are `p.a.b`.
    let dotted = func(&mut store, Some("p"), "a.b");
    let plain = func(&mut store, Some("p.a"), "b");
    assert!(same_id(&store, dotted, plain));
    assert!(same_id(&store, plain, dotted));
    let other = func(&mut store, Some("p"), "a.c");
    assert!(!same_id(&store, dotted, other));
    assert!(!same_id(&store, other, plain));
    let apart = func(&mut store, Some("q"), "b");
    assert!(!same_id(&store, plain, apart));
}

#[test]
fn an_interface_value_is_comparable_and_a_type_parameter_over_any_is_not() {
    let mut store = Store::new();
    let any = store.universe.empty_interface;
    assert!(comparable(&store, any));
    let param = tparam(&mut store, "P");
    assert!(!comparable(&store, param));
}

#[test]
fn every_basic_type_but_the_untyped_nil_is_comparable() {
    // Also the invalid type, as in Go. Basic types are answered before
    // anything else is looked at, and two of them without a comparison.
    let store = Store::new();
    for basic in Basic::ALL {
        let nil = basic == Basic::UntypedNil;
        assert_eq!(comparable(&store, basic.id()), !nil, "{basic:?}");
        for other in Basic::ALL {
            let same = basic.kind() == other.kind();
            assert_eq!(identical(&store, basic.id(), other.id()), same);
        }
    }
    assert!(identical(&store, Basic::Byte.id(), Basic::Uint8.id()));
    assert!(!identical(&store, Basic::Int32.id(), Basic::Int.id()));
}

#[test]
fn a_struct_with_a_field_without_a_type_is_not_comparable() {
    let mut store = Store::new();
    let name = store.names.intern("f");
    let field = store
        .objects
        .push(Object::field(Pos::NONE, None, name, false));
    let fields = new_struct(&mut store, &[field], &[]).unwrap();
    assert!(!comparable(&store, fields));
}

#[test]
fn only_a_type_parameter_takes_a_constraint() {
    let mut store = Store::new();
    let any = store.universe.empty_interface;
    assert!(!set_constraint(&mut store, Basic::Int.id(), any));
    let param = tparam(&mut store, "P");
    assert!(set_constraint(&mut store, param, Basic::Int.id()));
}
