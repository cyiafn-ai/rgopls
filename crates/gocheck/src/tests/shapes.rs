//! What no record shows of struct and function types: the scope that
//! a function type keeps and the package of a field.

use gotypes::{ObjId, Signature, Store, Type, names};

use super::deep::checked;
use crate::Checked;

/// The variable `name` of the package.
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

#[test]
fn a_field_belongs_to_the_package_that_writes_it() {
    let src = "package p\n\nvar s struct { a int; B string; T }\ntype T int\n";
    let owners = checked(src, |store, checked| {
        let typ = store.objects.get(variable(store, checked, "s")?)?.typ?;
        let Type::Struct(written) = store.types.get(typ) else {
            return None;
        };
        let fields = written.fields.of(&store.types.pools().objs);
        let owner = |&field: &ObjId| store.objects.get(field)?.pkg;
        Some(fields.iter().map(owner).collect::<Vec<_>>())
    });
    let pkg = checked(src, |_, checked| checked.pkg).ok();
    assert_eq!(owners, Ok(Some(vec![pkg; 3])));
}
