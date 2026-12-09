//! What implements what where the records do not reach: the functions
//! as a caller has them, the texts as a package sees them, and what is
//! asked with a type that Go's functions do not take.

use super::machine::{Item, Machine};
use crate::{
    Basic, NoCommon, Qualifier, TypeId, Unmet, Why, assertable_to, assertion_lacks, common_under,
    implements, missing_cause, satisfies, unmet, unmet_cause,
};

/// The defined type `T` over `int` with the method `M()`.
const HAS_M: &str = "tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod";

/// The interface of the method `M()`.
const WANTS_M: &str = "sig:0:0:0:0:0:0 func:1:M iface:1:0";

/// The interface of the method `M(x int)`.
const WANTS_M_OF_INT: &str = "basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0";

/// A machine that ran `program`, and the type it left under the top
/// and the one on top.
fn pair(program: &str) -> (Machine, TypeId, TypeId) {
    let mut machine = Machine::new();
    let Some(Item::Type(Some(top))) = machine.run(program) else {
        panic!("no type on top");
    };
    let under = machine.some_type().unwrap();
    (machine, under, top)
}

/// The cause for which `v` does not implement `t`, as package 1 sees
/// it.
fn cause(machine: &Machine, v: TypeId, t: TypeId) -> Option<String> {
    let [first, ..] = machine.pkgs;
    let found = unmet(&machine.store, v, t, false)?;
    unmet_cause(
        &machine.store,
        (v, t),
        &found,
        false,
        Qualifier::RelativeTo(first),
    )
}

#[test]
fn a_type_with_the_methods_of_an_interface_implements_it() {
    let (machine, v, t) = pair(&format!("{HAS_M} {WANTS_M}"));
    let store = &machine.store;
    assert!(implements(store, v, t));
    assert!(satisfies(store, v, t));
    assert_eq!(unmet(store, v, t, false), None);
    assert!(assertable_to(store, t, v));
    assert_eq!(assertion_lacks(store, t, v), None);
    let int = Basic::Int.id();
    assert!(!implements(store, int, t));
    assert!(!satisfies(store, int, t));
    assert!(!assertable_to(store, t, int));
    let lacking = assertion_lacks(store, t, int).unwrap();
    assert_eq!(lacking.why, Why::NotFound);
    assert_eq!(
        missing_cause(store, int, &lacking, Qualifier::Path).as_deref(),
        Some("(missing method M)")
    );
    assert_eq!(unmet(store, int, t, false), Some(Unmet::Method(lacking)));
}

#[test]
fn only_a_constraint_takes_an_interface_for_comparable() {
    let (machine, v, t) = pair("univ:any univ:comparable");
    let store = &machine.store;
    assert!(!implements(store, v, t));
    assert!(satisfies(store, v, t));
    assert_eq!(unmet(store, v, t, false), Some(Unmet::NotComparable));
    assert_eq!(unmet(store, v, t, true), None);
    assert_eq!(
        cause(&machine, v, t).as_deref(),
        Some("any does not implement comparable")
    );
}

#[test]
fn what_is_no_interface_is_implemented_by_nothing() {
    let (machine, v, t) = pair("basic:2 basic:17");
    let store = &machine.store;
    assert!(!implements(store, v, t));
    assert!(!satisfies(store, v, t));
    assert_eq!(unmet(store, v, t, true), Some(Unmet::NotInterface));
    assert_eq!(
        cause(&machine, v, t).as_deref(),
        Some("int does not implement string (string is not an interface)")
    );
    // Go's AssertableTo takes an interface alone, and its checker
    // panics for anything else.
    assert!(!assertable_to(store, v, t));
    assert_eq!(assertion_lacks(store, v, t), None);
}

/// `T` over `int` kept as 1, and `U` over `int` with the method
/// `M(struct{x T})` whose field is of package 1, under an interface
/// that wants the method with a field of package 2.
const FIELDS_OF_TWO_PACKAGES: &str = "tname:1:T basic:2 named keep:1 tname:1:U basic:2 named dup \
    var:1:r load:1 field:1:x:0 struct:1 param:1:p sig:1:0:0:1:0:0 func:1:M addmethod load:1 \
    field:2:x:0 struct:1 param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0";

/// The defined type `M` over `int` under an interface of the defined
/// type `N` and `string`.
const NOT_A_TERM: &str =
    "tname:1:M basic:2 named tname:1:N basic:2 named basic:17 union:2:00 iface:0:1";

#[test]
fn a_cause_names_types_as_the_package_sees_them_but_for_what_go_writes_in_full() {
    let wrong_type = format!("{HAS_M} {WANTS_M_OF_INT}");
    let cases = [
        (
            wrong_type.as_str(),
            "T does not implement interface{M(x int)} (wrong type for method M)\n\t\thave \
             M()\n\t\twant M(int)",
        ),
        // Two methods of one text are told apart with full paths and
        // the package of a field.
        (
            FIELDS_OF_TWO_PACKAGES,
            "U does not implement interface{M(p struct{x T})} (wrong type for method \
             M)\n\t\thave M(struct{x example.com/a.T /* package example.com/a */ })\n\t\twant \
             M(struct{x example.com/a.T /* package example.com/long/b */ })",
        ),
        // The terms that a type is missing in are written by
        // themselves.
        (
            NOT_A_TERM,
            "M does not implement interface{N | string} (M missing in example.com/a.N | string)",
        ),
    ];
    for (program, text) in cases {
        let (machine, v, t) = pair(program);
        assert_eq!(cause(&machine, v, t).as_deref(), Some(text), "{program}");
    }
}

#[test]
fn the_shared_underlying_type_is_the_one_of_a_plain_type() {
    let mut machine = Machine::new();
    let program = "tname:1:C basic:2 chan:1 named basic:2 chan:2 union:2:00 iface:0:1 tparam:1:P";
    let Some(Item::Type(Some(param))) = machine.run(program) else {
        panic!("no type parameter");
    };
    let [first, ..] = machine.pkgs;
    let store = &machine.store;
    let int = Basic::Int.id();
    assert_eq!(common_under(store, int), Ok(int));
    let none = common_under(store, param).unwrap_err();
    assert!(matches!(none, NoCommon::Directions(..)));
    assert_eq!(
        none.text(store, Qualifier::RelativeTo(first)),
        "channels C and <-chan int have conflicting directions"
    );
}
