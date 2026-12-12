//! Tests of the crate.

use crate::{Basic, Qualifier, Store, Type, names, object_string, type_string};

#[test]
fn the_universe_has_the_names_of_go() {
    let store = Store::new();
    let all = names(&store, store.universe.scope).join(" ");
    assert_eq!(
        all,
        "any append bool byte cap clear close comparable complex complex128 complex64 copy \
         delete error false float32 float64 imag int int16 int32 int64 int8 iota len make max \
         min new nil panic print println real recover rune string true uint uint16 uint32 \
         uint64 uint8 uintptr"
    );
    let unsafe_scope = store
        .packages
        .get(store.universe.unsafe_pkg)
        .map(|pkg| pkg.scope);
    let all = unsafe_scope.map(|scope| names(&store, scope).join(" "));
    assert_eq!(
        all.as_deref(),
        Some("Add Alignof Offsetof Pointer Sizeof Slice SliceData String StringData")
    );
}

#[test]
fn predeclared_objects_read_as_in_go() {
    let store = Store::new();
    let text = |name: &str| {
        let name = store.names.find(name)?;
        let obj = store.scopes.lookup(store.universe.scope, name)?;
        Some(object_string(&store, obj, Qualifier::Path))
    };
    assert_eq!(
        text("error").as_deref(),
        Some("type error interface{Error() string}")
    );
    assert_eq!(text("any").as_deref(), Some("type any = interface{}"));
    assert_eq!(
        text("comparable").as_deref(),
        Some("type comparable interface{comparable}")
    );
    assert_eq!(text("byte").as_deref(), Some("type byte"));
    assert_eq!(text("int").as_deref(), Some("type int"));
    assert_eq!(text("iota").as_deref(), Some("const iota untyped int"));
    assert_eq!(text("nil").as_deref(), Some("nil"));
    assert_eq!(text("len").as_deref(), Some("builtin len"));
}

#[test]
fn a_type_is_sixteen_bytes() {
    assert_eq!(size_of::<Type>(), 16);
    assert_eq!(size_of::<crate::Object>(), 36);
    assert_eq!(size_of::<crate::Scope>(), 40);
    let mut store = Store::new();
    let pointer = store.types.push(Type::Pointer(Basic::UnsafePointer.id()));
    let slice = store.types.push(Type::Slice(pointer));
    assert_eq!(
        type_string(&store, Some(slice), Qualifier::Path),
        "[]*unsafe.Pointer"
    );
}

mod alias;
mod arenas;
mod bounds;
mod exprs;
mod fields;
mod generic;
mod implementing;
mod inferred;
mod inferring;
mod instances;
mod late;
mod machine;
mod members;
mod methods;
mod recorded;
mod same;
mod satisfies;
mod scopes;
mod selects;
mod sets;
mod sizes;
mod text;
mod unifying;
mod watched;
mod words;
