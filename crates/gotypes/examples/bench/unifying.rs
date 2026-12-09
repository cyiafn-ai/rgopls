//! The cases of `unify/`: what the inference of type arguments asks
//! for one argument of a call, each with a unifier of its own.

use std::error::Error;
use std::hint::black_box;

use gotypes::{
    Basic, Mode, PkgId, Signature, Store, Type, TypeId, Unifier, VarKind, instantiate,
    new_interface, new_signature,
};
use stopwatch::report;

use super::generics::container;
use super::implementing::slices;
use super::{methods, named, named_over, record, type_param, var, with_plain};

/// `func(a first, b []second)`.
fn function(store: &mut Store, first: TypeId, second: TypeId) -> Option<TypeId> {
    let slice = store.types.push(Type::Slice(second));
    let params =
        [("a", first), ("b", slice)].map(|(name, typ)| var(store, VarKind::Param, name, typ));
    let params = store.types.tuple(&params);
    new_signature(
        store,
        Signature {
            params,
            ..Signature::EMPTY
        },
        &[],
        &[],
    )
}

/// A pattern with type parameters and a type to hold against it.
type Pair = (&'static str, TypeId, TypeId);

/// The two type parameters `P` and `Q` that a unifier finds types for,
/// and the pairs of the cases.
type Cases = ([TypeId; 2], [Pair; 7]);

fn pairs(store: &mut Store, pkg: PkgId, plain: TypeId) -> Option<Cases> {
    let p = type_param(store, pkg, "P")?;
    let q = type_param(store, pkg, "Q")?;
    let (int, string) = (Basic::Int.id(), Basic::String.id());
    let [slice, ints] = [p, int].map(|elem| store.types.push(Type::Slice(elem)));
    let generic = container(store, pkg)?;
    let over = named_over(store, pkg, "S", ints)?;
    let five = methods(store, pkg, plain);
    Some((
        [p, q],
        [
            ("unify/slice", slice, ints),
            (
                "unify/func",
                function(store, p, q)?,
                function(store, int, string)?,
            ),
            (
                "unify/struct",
                record(store, pkg, [p, int, int, int, int, int, int, int])?,
                record(store, pkg, [int; 8])?,
            ),
            (
                "unify/named",
                instantiate(store, None, generic, &[p])?,
                instantiate(store, None, generic, &[int])?,
            ),
            ("unify/under", slice, over),
            (
                "unify/methods",
                new_interface(store, &five, &[])?,
                named(store, pkg, "T", plain)?,
            ),
            ("unify/core", slices(store, pkg)?, slice),
        ],
    ))
}

/// The cases that unify a parameter type with the type of an argument.
pub fn unifying() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, plain) = with_plain().ok_or("the store is full")?;
    let (tparams, pairs) = pairs(&mut store, pkg, plain).ok_or("no types")?;
    let store = &store;
    for (name, x, y) in pairs {
        report(name, || {
            let mut unifier = Unifier::new(store, black_box(&tparams), &[], true);
            usize::from(unifier.unify(Some(black_box(x)), Some(black_box(y)), Mode::Assign))
        })?;
    }
    Ok(())
}
