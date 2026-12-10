//! The packages that `go/types` does not come back from: it never
//! ends on some and panics on others. No record has Go's answer for
//! them, so these tests hold what the checker does instead: it ends,
//! reports what it found and says that it is stuck. And what a caller
//! finds in the store for a declared type when the check is over.

use gotypes::{Basic, Store, Type, TypeId};

use crate::tests::deep::checked;
use crate::{Config, Unchecked, check};

/// The messages of the errors of the package of the one file `src`,
/// and whether the checker is stuck on it.
fn outcome(src: &str) -> (Vec<String>, bool) {
    let read = checked(src, |_, checked| {
        let said = checked.errors.iter().map(|error| error.msg.clone());
        (said.collect(), checked.stuck)
    });
    read.unwrap()
}

/// The messages `said` as texts that own themselves.
fn owned(said: &[&str]) -> Vec<String> {
    said.iter().map(|&msg| msg.to_owned()).collect()
}

#[test]
fn a_ring_of_names_behind_parentheses_is_reported_where_go_never_ends() {
    // Go finds a ring of bare names before it checks, and misses one
    // behind parentheses. It then looks for what is under the type
    // without end: at the latest when the check is over.
    let itself = owned(&["invalid recursive type: A refers to itself"]);
    assert_eq!(
        outcome("package p\n\ntype A (B)\ntype B = A\n"),
        (itself, false)
    );
    let each_other = [
        "invalid recursive type A",
        "\tA refers to B",
        "\tB refers to A",
    ];
    assert_eq!(
        outcome("package p\n\ntype A (B)\ntype B (A)\nvar x A\n"),
        (owned(&each_other), false)
    );
    // A value of the type that is used asks what is under it.
    let used = [
        "invalid operation: x == x (operator == not defined on A)",
        "invalid recursive type: A refers to itself",
    ];
    for ring in ["type A (B)\ntype B = A", "type A (A)"] {
        let src = format!("package p\n\n{ring}\nvar x A\nvar y = x == x\n");
        assert_eq!(outcome(&src), (owned(&used), true));
    }
}

#[test]
fn where_go_panics_the_checker_is_stuck_and_goes_on() {
    // A conversion to a pointer to an alias whose declaration is not
    // read to its end: Go asks what is under the alias, which is nil.
    let alias = "package p\n\ntype T = A\ntype A = [nil + (*T)(a)]V\ntype V int\nvar a []int\n";
    let said = owned(&["cannot convert a (variable of type []int) to type *T"]);
    assert_eq!(outcome(alias), (said, true));
    // A constant without a value that gets a defined type with the
    // invalid type under it: Go asserts that the type is one of
    // constants.
    let unknown = "package p\n\nvar d U = 017 << 1074\ntype U A\n";
    let said = owned(&["undefined: A", "constant shift overflow"]);
    assert_eq!(outcome(unknown), (said, true));
    // A selector that looks through an embedded field whose type is
    // still being declared: Go asserts that the type has one under
    // it.
    let embedded = "package p\n\ntype S struct {\n\tf int\n\tg [T.f]int\n}\ntype T struct{ S }\n";
    let (said, stuck) = outcome(embedded);
    assert!(stuck, "{said:?}");
}

#[test]
fn where_the_stack_of_go_overflows_the_package_is_declined() {
    // Two aliases, an interface and a struct, that hold each other
    // with no defined type between them: Go looks for a type that
    // holds itself and never comes to one it knows.
    let src = "package p\n\ntype T = interface{ U }\ntype U = struct{ y V; T }\ntype W struct{ U }\ntype V struct{ x *T }\n";
    let declined = checked(src, |_, _| ());
    assert_eq!(declined, Err(Unchecked::Deep));
}

#[test]
fn a_lookup_through_structs_that_embed_each_other_ends() {
    // Two structs without a name that embed each other behind a
    // pointer. Beside `T` Go reports no cycle of them, and then looks
    // for a name that they do not have without end: a walk enters a
    // defined type once, and these have no name.
    let ring =
        "type T struct{ y U }\ntype A struct{ B }\ntype U = struct{ A; *B }\ntype B = struct{ U }";
    let itself = "invalid recursive type: A refers to itself";
    let asked = [
        (
            "var b = U{x: 1}",
            "unknown field x in struct literal of type U",
        ),
        (
            "var b = B{x: 1}",
            "unknown field x in struct literal of type B",
        ),
        (
            "var b = A{x: 1}",
            "unknown field x in struct literal of type A",
        ),
        (
            "var u U\nvar b = u.x",
            "u.x undefined (type U has no field or method x)",
        ),
        (
            "var u *U\nvar b = u.x",
            "u.x undefined (type *U has no field or method x)",
        ),
        (
            "var u U\nvar i interface{ m() } = u",
            "cannot use u (variable of struct type U) as interface{m()} value in variable declaration: struct{A; *B} does not implement interface{m()} (missing method m)",
        ),
    ];
    for (asks, missing) in asked {
        let src = format!("package p\n\n{ring}\n{asks}\n");
        let (mut said, stuck) = outcome(&src);
        said.sort_by_key(|msg| msg != itself);
        assert_eq!((said, stuck), (owned(&[itself, missing]), true), "{asks}");
    }
    // A name that they have is found, as Go finds it.
    let src = format!("package p\n\n{ring}\nvar u U\nvar b = u.A.B.U\n");
    assert_eq!(outcome(&src), (owned(&[itself]), false));
}

#[test]
fn a_package_that_go_answers_is_not_stuck() {
    let plain = "package p\n\ntype T [2]T\ntype U = *U\nvar a T = 1\n";
    let (said, stuck) = outcome(plain);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(!stuck);
    // Nor is a package without files.
    let mut store = Store::new();
    let empty = check(&mut store, &Config::default(), "p", &[]).unwrap();
    assert!(!empty.stuck && empty.errors.is_empty());
}

#[test]
fn a_declared_type_has_what_it_stands_for_when_the_check_is_over() {
    // Nothing asks what is under `T` while this package is checked.
    let settled = checked(
        "package p\n\ntype T []int\ntype A = T\n",
        |store, checked| {
            let scope = store.packages.get(checked.pkg).unwrap().scope;
            let declared = |name: &str| -> TypeId {
                let name = store.names.find(name).unwrap();
                let obj = store.scopes.lookup(scope, name).unwrap();
                store.objects.get(obj).unwrap().typ.unwrap()
            };
            let (t, a) = (declared("T"), declared("A"));
            let (Type::Named(named), Type::Alias(alias)) = (store.types.get(t), store.types.get(a))
            else {
                panic!("no declared types");
            };
            let under = store.types.named(named).unwrap().underlying;
            let ints =
                under.is_some_and(|under| store.types.get(under) == Type::Slice(Basic::Int.id()));
            (ints, store.types.alias(alias).unwrap().actual == Some(t))
        },
    );
    assert_eq!(settled.unwrap(), (true, true));
}
