//! Go's `TestIsAlias`, from `object_test.go` of `go/types`. The other
//! tests of that file need the type checker.

use gosyntax::ast::Pos;

use crate::{
    Basic, ObjId, ObjKind, Object, PkgId, Store, TypeId, is_alias, name, new_interface, new_named,
    new_package, new_struct, new_type_param,
};

/// Go's `NewTypeName`.
fn type_name(store: &mut Store, pkg: Option<PkgId>, text: &str, typ: Option<TypeId>) -> ObjId {
    let name = store.names.intern(text);
    let object = Object::type_name(Pos::NONE, pkg, name).of(typ);
    store.objects.push(object)
}

#[test]
fn predeclared_types_are_aliases_as_go_says() {
    let store = Store::new();
    assert!(!is_alias(&store, store.universe.pointer));
    let mut checked = Vec::new();
    for obj in store.scopes.objects(store.universe.scope) {
        let is_type = store
            .objects
            .get(obj)
            .is_some_and(|object| object.kind == ObjKind::TypeName);
        if is_type {
            let text = name(&store, obj);
            let want = matches!(text, "any" | "byte" | "rune");
            assert_eq!(is_alias(&store, obj), want, "{text}");
            checked.push(text);
        }
    }
    assert_eq!(checked.len(), 22, "{checked:?}");
}

#[test]
fn other_type_names_are_aliases_as_go_says() {
    let mut store = Store::new();
    let pkg = Some(new_package(&mut store, "p", "p"));
    let t1 = type_name(&mut store, pkg, "t1", None);
    let empty = new_struct(&mut store, &[], &[]);
    let n1 = new_named(&mut store, t1, empty, &[]);
    assert_ne!(n1, None);
    let t5 = type_name(&mut store, pkg, "t5", None);
    assert_ne!(new_type_param(&mut store, t5, None), None);
    let int32 = Some(Basic::Int32.id());
    let any = new_interface(&mut store, &[], &[]);
    let tests = [
        // No type yet.
        (type_name(&mut store, None, "t0", None), false),
        (type_name(&mut store, pkg, "t0", None), false),
        // The type name refers to a named type and the other way round.
        (t1, false),
        // The type name refers to an unnamed type.
        (type_name(&mut store, None, "t2", any), true),
        // It refers to a named type with a different type name.
        (type_name(&mut store, pkg, "t3", n1), true),
        // It refers to a basic type with a different name.
        (type_name(&mut store, None, "t4", int32), true),
        // It refers to a basic type with the same name.
        (type_name(&mut store, None, "int32", int32), false),
        // It is declared in a package outside the universe.
        (type_name(&mut store, pkg, "int32", int32), true),
        // It refers to the basic type rune, which is an alias already.
        (
            type_name(&mut store, None, "rune", Some(Basic::Rune.id())),
            true,
        ),
        // It refers to a type parameter and the other way round.
        (t5, false),
    ];
    for (at, (obj, want)) in tests.into_iter().enumerate() {
        assert_eq!(is_alias(&store, obj), want, "test {at}");
    }
}
