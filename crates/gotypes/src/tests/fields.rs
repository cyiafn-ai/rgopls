//! Which fields `new_struct` refuses. Go's answers for the cases with
//! one of the recorder's packages are in the records; the others were
//! asked of Go 1.27 by hand.

use gosyntax::ast::Pos;

use crate::{Basic, ObjId, Object, PkgId, Store, TypeId, new_package, new_struct};

/// A field `text` of type `int`.
fn field(store: &mut Store, pkg: Option<PkgId>, text: &str) -> ObjId {
    let name = store.names.intern(text);
    let field = Object::field(Pos::NONE, pkg, name, false);
    store.objects.push(field.of(Some(Basic::Int.id())))
}

/// The struct of fields with these names in package `p`.
fn strukt(names: &[&str]) -> Option<TypeId> {
    let mut store = Store::new();
    let pkg = Some(new_package(&mut store, "p", "p"));
    let fields: Vec<ObjId> = names
        .iter()
        .map(|text| field(&mut store, pkg, text))
        .collect();
    new_struct(&mut store, &fields, &[])
}

#[test]
fn a_name_twice_among_few_or_many_fields_is_refused() {
    let all: Vec<String> = (0..40).map(|number| format!("f{number}")).collect();
    for count in [1, 2, 3, 15, 16, 17, 18, 40] {
        let names: Vec<&str> = all.iter().take(count).map(String::as_str).collect();
        assert_ne!(strukt(&names), None, "{count} fields");
        for (from, to) in [(0, count - 1), (count - 1, 0), (count / 2, 0), (0, 1)] {
            if from == to || to >= count {
                continue;
            }
            let mut twice = names.clone();
            twice[to] = names[from];
            assert_eq!(strukt(&twice), None, "{count} fields, {from} at {to}");
        }
    }
}

#[test]
fn blank_fields_are_not_the_same_field() {
    assert_ne!(strukt(&["_", "_", "a"]), None);
    assert_ne!(strukt(&["_", "_", "a.b"]), None);
    assert_ne!(strukt(&["_"; 20]), None);
}

#[test]
fn names_with_a_dot_are_compared_by_their_ids() {
    assert_eq!(strukt(&["a.b", "a.b"]), None);
    assert_ne!(strukt(&["a.b", "c.d", "a"]), None);
    // Go's id of an exported name is the name, and of another the path, a
    // dot and the name: `P.x` is both.
    let mut store = Store::new();
    let pkg = Some(new_package(&mut store, "P", "p"));
    let fields = [field(&mut store, None, "P.x"), field(&mut store, pkg, "x")];
    assert_eq!(new_struct(&mut store, &fields, &[]), None);
    let apart = [field(&mut store, None, "Q.x"), field(&mut store, pkg, "x")];
    assert_ne!(new_struct(&mut store, &apart, &[]), None);
}

#[test]
fn two_packages_with_one_path_are_one_package() {
    let mut store = Store::new();
    let [p, q] = ["p", "q"].map(|name| Some(new_package(&mut store, "P", name)));
    let other = Some(new_package(&mut store, "Q", "q"));
    let same = [field(&mut store, p, "x"), field(&mut store, q, "x")];
    assert_eq!(new_struct(&mut store, &same, &[]), None);
    let apart = [field(&mut store, p, "x"), field(&mut store, other, "x")];
    assert_ne!(new_struct(&mut store, &apart, &[]), None);
    let exported = [field(&mut store, p, "X"), field(&mut store, other, "X")];
    assert_eq!(new_struct(&mut store, &exported, &[]), None);
}
