//! The cases of `infer/`: the type arguments of one call of a generic
//! function, from the types of its arguments.

use std::error::Error;
use std::hint::black_box;

use gotypes::{
    Argument, ArgumentKind, Basic, Call, PkgId, Qualifier, Store, Type, TypeId, Wording, infer,
    new_context, new_interface, new_type_param,
};
use stopwatch::report;

use super::{declares, methods, named, slice_and_element, type_param, with_plain};

/// One call: its name, the type parameters, the type arguments that
/// are given, and the types of the parameters with their arguments.
struct Case {
    name: &'static str,
    tparams: Vec<TypeId>,
    targs: Vec<Option<TypeId>>,
    params: Vec<TypeId>,
    args: Vec<Argument>,
}

impl Case {
    fn new(name: &'static str, tparams: &[TypeId], pairs: &[(TypeId, Argument)]) -> Self {
        let (params, args) = pairs.iter().copied().unzip();
        Self {
            name,
            tparams: tparams.to_vec(),
            targs: Vec::new(),
            params,
            args,
        }
    }
}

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

fn cases(store: &mut Store, pkg: PkgId, plain: TypeId) -> Option<[Case; 7]> {
    let p = type_param(store, pkg, "P")?;
    let q = type_param(store, pkg, "Q")?;
    let (int, string) = (Basic::Int.id(), Basic::String.id());
    let [of_p, of_q, ints, strings] =
        [p, q, int, string].map(|elem| store.types.push(Type::Slice(elem)));
    let [slice, elem] = slice_and_element(store, pkg)?;
    let five = methods(store, pkg, plain);
    let wanted = new_interface(store, &five, &[])?;
    let obj = declares(store, pkg, "M");
    let with_methods = new_type_param(store, obj, Some(wanted))?;
    let has_them = named(store, pkg, "T", plain)?;
    let mut given = Case::new(
        "infer/given",
        &[p, q],
        &[(p, value(int)), (q, value(string))],
    );
    given.targs.push(Some(int));
    Some([
        Case::new("infer/slice", &[p], &[(of_p, value(ints))]),
        Case::new(
            "infer/two",
            &[p, q],
            &[(p, value(int)), (of_q, value(strings))],
        ),
        Case::new("infer/core", &[slice, elem], &[(slice, value(ints))]),
        Case::new(
            "infer/untyped",
            &[p],
            &[
                (p, constant(Basic::UntypedInt)),
                (p, constant(Basic::UntypedFloat)),
            ],
        ),
        given,
        Case::new(
            "infer/methods",
            &[with_methods],
            &[(with_methods, value(has_them))],
        ),
        Case::new("infer/fails", &[p], &[(of_p, value(int))]),
    ])
}

/// The cases that infer the type arguments of a call. Each prints how
/// many it inferred, which is none for the last: that one writes the
/// text of its error, as Go does.
pub fn inferring() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, plain) = with_plain().ok_or("the store is full")?;
    let cases = cases(&mut store, pkg, plain).ok_or("no types")?;
    let ctxt = new_context(&mut store);
    for case in cases {
        let call = Call {
            tparams: &case.tparams,
            targs: &case.targs,
            params: &case.params,
            args: &case.args,
            interfaces: true,
        };
        let wording = Wording {
            qualifier: Qualifier::Name(pkg),
            tparams: &case.tparams,
            detail: "a0",
            reverse: false,
        };
        report(case.name, || {
            match infer(&mut store, ctxt, black_box(&call)) {
                Some(Ok(targs)) => targs.len(),
                Some(Err(why)) => {
                    // Go writes its error where it finds it.
                    black_box(why.text(&store, &wording));
                    0
                }
                None => 0,
            }
        })?;
    }
    Ok(())
}
