//! Inference where the records do not reach: two type parameters that
//! share a type and get untyped arguments of two kinds, of which Go
//! takes one or the other, the context that finds an instance again,
//! what a caller gets for an invalid argument, arguments that are not
//! as many as the parameters, more type arguments than type parameters
//! beside an invalid argument, a method without a type, and the room
//! of a walk for type parameters that is used again.

use super::machine::Machine;
use crate::compare::Compare;
use crate::parameterized::{Met, parameterized};
use crate::{
    Argument, ArgumentKind, Basic, Call, Inferred, Known, Qualifier, TypeId, Uninferred, Wording,
    identical, infer, instantiate, new_context,
};

/// A value of the type `typ`.
const fn value(typ: TypeId) -> Argument {
    Argument {
        typ,
        kind: ArgumentKind::Value,
    }
}

/// An untyped constant of the kind `kind`.
const fn constant(kind: Basic) -> Argument {
    Argument {
        typ: kind.id(),
        kind: ArgumentKind::Other,
    }
}

/// What is inferred for `tparams` with no type argument given.
fn inferred(
    machine: &mut Machine,
    tparams: &[TypeId],
    params: &[TypeId],
    args: &[Argument],
) -> Option<Inferred> {
    let call = Call {
        tparams,
        targs: &[],
        params,
        args,
        interfaces: true,
    };
    infer(&mut machine.store, None, &call)
}

#[test]
fn type_parameters_that_share_a_type_take_the_default_of_the_later_one() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P");
    let q = machine.made("univ:any tparam:1:Q");
    let (int, float) = (constant(Basic::UntypedInt), constant(Basic::UntypedFloat));
    // An argument of the type Q for a parameter of the type P makes
    // the two share what they stand for.
    let found = inferred(&mut machine, &[p, q], &[p, p, q], &[value(q), int, float]);
    assert_eq!(found, Some(Ok(vec![Basic::Float64.id(); 2])));
    let found = inferred(&mut machine, &[p, q], &[p, q, p], &[value(q), float, int]);
    assert_eq!(found, Some(Ok(vec![Basic::Int.id(); 2])));
    // Without the first argument each has a type of its own.
    let found = inferred(&mut machine, &[p, q], &[p, q], &[int, float]);
    assert_eq!(found, Some(Ok(vec![Basic::Int.id(), Basic::Float64.id()])));
}

#[test]
fn an_error_names_the_package_of_a_type_unless_it_is_the_checked_one() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P");
    let list = machine.made("univ:any tparam:1:P keep:1 slice");
    let tparam = machine.made("load:1");
    assert_ne!(p, tparam);
    let [here, there, ..] = machine.pkgs;
    for (program, package, text) in [
        ("tname:1:T basic:2 named", here, "T"),
        ("tname:2:T basic:2 named", here, "b.T"),
        ("tname:2:T basic:2 named", there, "T"),
        ("tname:1:T basic:2 named", there, "a.T"),
    ] {
        let named = machine.made(program);
        let why = inferred(&mut machine, &[tparam], &[list], &[value(named)])
            .unwrap()
            .unwrap_err();
        let expected = Uninferred::Mismatch {
            arg: 0,
            typ: named,
            param: list,
            known: Known::Nothing,
        };
        assert_eq!(why, expected);
        let wording = Wording {
            qualifier: Qualifier::Name(package),
            tparams: &[tparam],
            detail: "x",
            reverse: false,
        };
        assert_eq!(
            why.text(&machine.store, &wording),
            Some(format!(
                "type {text} of x does not match []P (cannot infer P)"
            ))
        );
    }
}

#[test]
fn an_invalid_argument_gives_no_type_arguments_and_no_text() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P");
    let int = Basic::Int.id();
    let invalid = Argument {
        typ: int,
        kind: ArgumentKind::Invalid,
    };
    let given = [Some(int)];
    let mut call = Call {
        tparams: &[p],
        targs: &[],
        params: &[p, p],
        args: &[value(int), invalid],
        interfaces: true,
    };
    let found = infer(&mut machine.store, None, &call);
    assert_eq!(found, Some(Err(Uninferred::Invalid)));
    let wording = Wording {
        qualifier: Qualifier::Path,
        tparams: &[p],
        detail: "x",
        reverse: false,
    };
    assert_eq!(Uninferred::Invalid.text(&machine.store, &wording), None);
    // Type arguments that are all given are the answer whatever the
    // arguments are.
    call.targs = &given;
    assert_eq!(infer(&mut machine.store, None, &call), Some(Ok(vec![int])));
}

#[test]
fn parameters_and_arguments_are_as_many() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P");
    let int = value(Basic::Int.id());
    assert_eq!(inferred(&mut machine, &[p], &[p], &[]), None);
    assert_eq!(inferred(&mut machine, &[p], &[p], &[int, int]), None);
    assert_eq!(inferred(&mut machine, &[p], &[], &[int]), None);
    let found = inferred(&mut machine, &[p], &[p], &[int]);
    assert_eq!(found, Some(Ok(vec![int.typ])));
}

#[test]
fn type_arguments_are_no_more_than_type_parameters() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P");
    let int = Basic::Int.id();
    let invalid = Argument {
        typ: int,
        kind: ArgumentKind::Invalid,
    };
    let call = Call {
        tparams: &[p],
        targs: &[None, Some(int)],
        params: &[p],
        args: &[invalid],
        interfaces: true,
    };
    // Go asserts the counts before it looks at an argument.
    assert_eq!(infer(&mut machine.store, None, &call), None);
}

#[test]
fn a_method_without_a_type_ends_the_inference() {
    let mut machine = Machine::new();
    let p = machine.made("sig:0:0:0:0:0:0 func:1:M iface:1:0 tparam:1:P");
    let typed =
        machine.made("tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod");
    let found = inferred(&mut machine, &[p], &[p], &[value(typed)]);
    assert_eq!(found, Some(Ok(vec![typed])));
    // The checker declares a method that it finds without a type, and
    // has no declaration for this one.
    let untyped = machine.made("tname:1:U basic:2 named niltype func:1:M addmethod");
    assert_eq!(inferred(&mut machine, &[p], &[p], &[value(untyped)]), None);
}

#[test]
fn the_context_of_the_caller_finds_an_instance_again() {
    let mut machine = Machine::new();
    let generic = machine.made(
        "univ:any tparam:1:E keep:5 tname:1:G niltype named load:5 settparams:1 \
         load:5 field:1:f:0 struct:1 setunder keep:6",
    );
    let q = machine.made("univ:any tparam:1:Q keep:11");
    // P is constrained by G[Q].
    machine.made("univ:any tparam:1:P keep:10 load:6 load:11 inst:1:0 union:1:0 iface:0:1 setconstraint load:10");
    let p = machine.made("load:10");
    let int = Basic::Int.id();
    let ctxt = new_context(&mut machine.store);
    let kept = instantiate(&mut machine.store, ctxt, generic, &[int]).unwrap();
    let call = Call {
        tparams: &[p, q],
        targs: &[],
        params: &[q],
        args: &[value(int)],
        interfaces: true,
    };
    assert_eq!(
        infer(&mut machine.store, ctxt, &call),
        Some(Ok(vec![kept, int]))
    );
    let fresh = infer(&mut machine.store, None, &call).unwrap().unwrap();
    let [first, second] = fresh.as_slice() else {
        panic!("{fresh:?}");
    };
    assert_ne!(*first, kept);
    assert!(identical(&machine.store, *first, kept));
    assert_eq!(*second, int);
}

#[test]
fn a_walk_for_type_parameters_counts_nothing_of_the_walk_before() {
    let mut machine = Machine::new();
    let p = machine.made("univ:any tparam:1:P keep:10");
    let q = machine.made("univ:any tparam:1:Q");
    // More types inside each other than a list of them is searched.
    let deep = machine.made(&format!("load:10{}", " slice".repeat(40)));
    let twice = machine.made("load:10 slice keep:30 field:1:a:0 load:30 field:1:b:0 struct:2");
    let mut met = Met::default();
    let mut cx = Compare::new(&machine.store);
    assert!(parameterized(&mut cx, &mut met, &[p], deep));
    assert!(parameterized(&mut cx, &mut met, &[p], deep));
    // The slice of P that the first walk found is nothing to Q.
    assert!(parameterized(&mut cx, &mut met, &[p], twice));
    assert!(!parameterized(&mut cx, &mut met, &[q], twice));
}
