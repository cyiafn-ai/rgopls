//! What no record shows of struct, function and generic types: the
//! scope that a function type keeps and the package of a field and of
//! a type parameter.

use gotypes::{ObjId, Signature, Store, Type, TypeId, names, type_params};

use super::deep::checked;
use crate::Checked;

/// The variable or other object `name` of the package.
pub(super) fn variable(store: &Store, checked: &Checked, name: &str) -> Option<ObjId> {
    let scope = store.packages.get(checked.pkg)?.scope;
    store.scopes.lookup(scope, store.names.find(name)?)
}

/// The function type of the variable `name` of the package.
pub(super) fn function(store: &Store, checked: &Checked, name: &str) -> Option<Signature> {
    let typ = store.objects.get(variable(store, checked, name)?)?.typ?;
    let Type::Signature(at) = store.types.get(typ) else {
        return None;
    };
    Some(store.types.signature(at))
}

#[test]
fn a_function_type_keeps_the_scope_of_its_parameters() {
    let src = "package p\n\nvar f func(a int, b string) (c bool)\n";
    let declared = checked(src, |store, checked| {
        let scope = function(store, checked, "f")?.scope?;
        Some(names(store, scope).join(" "))
    });
    assert_eq!(declared, Ok(Some("a b c".to_owned())));
}

/// What finds the objects that a type is made of.
type Parts = fn(&Store, TypeId) -> Option<Vec<ObjId>>;

/// Asserts that the `count` objects that `parts` finds in the type of
/// the object `name` belong to the package of `src`.
fn assert_owned(src: &str, name: &str, count: usize, parts: Parts) {
    let owned = checked(src, |store, checked| {
        let typ = store.objects.get(variable(store, checked, name)?)?.typ?;
        let owner = |obj: ObjId| store.objects.get(obj)?.pkg;
        let owners: Vec<_> = parts(store, typ)?.into_iter().map(owner).collect();
        Some(owners == vec![Some(checked.pkg); count])
    });
    assert_eq!(owned, Ok(Some(true)));
}

#[test]
fn a_field_belongs_to_the_package_that_writes_it() {
    let src = "package p\n\nvar s struct { a int; B string; T }\ntype T int\n";
    assert_owned(src, "s", 3, |store, typ| {
        let Type::Struct(written) = store.types.get(typ) else {
            return None;
        };
        Some(written.fields.of(&store.types.pools().objs).to_vec())
    });
}

#[test]
fn a_type_parameter_belongs_to_the_package_that_declares_it() {
    let src = "package p\n\ntype T[P, Q any] struct{}\n";
    assert_owned(src, "T", 2, |store, typ| {
        let params = type_params(store, typ).of(&store.types.pools().types);
        let object = |&param: &TypeId| {
            let Type::TypeParam(param) = store.types.get(param) else {
                return None;
            };
            Some(param.obj)
        };
        params.iter().map(object).collect()
    });
}
