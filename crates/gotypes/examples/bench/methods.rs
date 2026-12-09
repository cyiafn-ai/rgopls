//! The cases of `inst/` about methods: what a selector `x.m` and an
//! assignment to an interface ask of a value of type `G[T]`.

use std::error::Error;
use std::hint::black_box;

use gosyntax::ast::Pos;
use gotypes::{
    Basic, Lookup, Object, PkgId, Signature, Store, Type, TypeId, VarKind, add_method,
    expand_method, instantiate, lookup_field_or_method, method_set, missing_method, new_context,
    new_interface, new_signature, num_methods, settled,
};
use stopwatch::report;

use super::generics::{container, expanded, instances};
use super::{COUNT, REFUSED, package, type_param, var};

/// The methods of the generic type: `Get() R`, `Set(x R)` of a pointer
/// and `Len() int`.
const SHAPES: [(&str, bool); 3] = [("Get", false), ("Set", true), ("Len", false)];

/// The function `text` in `pkg`: of a pointer receiver when `pointer`,
/// it takes an `elem`, otherwise it gives one, or an `int` when it is
/// `Len`. `recv` is the type the receiver names, if the function is a
/// method.
fn function(
    store: &mut Store,
    pkg: PkgId,
    (text, pointer): (&str, bool),
    (recv, elem): (Option<TypeId>, TypeId),
) -> Option<gotypes::ObjId> {
    let gives = if text == "Len" { Basic::Int.id() } else { elem };
    let (params, results) = if pointer {
        (vec![var(store, VarKind::Param, "x", elem)], Vec::new())
    } else {
        (Vec::new(), vec![var(store, VarKind::Result, "", gives)])
    };
    let recv = recv.map(|named| {
        let typ = if pointer {
            store.types.push(Type::Pointer(named))
        } else {
            named
        };
        var(store, VarKind::Recv, "r", typ)
    });
    let signature = Signature {
        recv,
        params: store.types.tuple(&params),
        results: store.types.tuple(&results),
        ..Signature::EMPTY
    };
    let rparams = if recv.is_some() {
        vec![elem]
    } else {
        Vec::new()
    };
    let signature = new_signature(store, signature, &rparams, &[])?;
    let name = store.names.intern(text);
    let func = Object::func(Pos::NONE, Some(pkg), name);
    Some(store.objects.push(func.of(Some(signature))))
}

/// The generic type `G[P any]` of `generics` with the three methods,
/// each declared as the checker declares it: with a type parameter `R`
/// of its own and the receiver `G[R]` or `*G[R]`.
fn container_with_methods(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let generic = container(store, pkg)?;
    for shape in SHAPES {
        let param = type_param(store, pkg, "R")?;
        let itself = instantiate(store, None, generic, &[param])?;
        let method = function(store, pkg, shape, (Some(itself), param))?;
        if !add_method(store, generic, method) {
            return None;
        }
    }
    Some(generic)
}

/// Asks an instance for each of its methods, and answers how many it
/// made.
fn methods(store: &mut Store, typ: TypeId) -> usize {
    let count = u32::try_from(num_methods(store, typ)).unwrap_or(0);
    (0..count)
        .filter(|&index| expand_method(store, typ, index).is_some())
        .count()
}

/// The cases that make the methods of instances, select one, list them
/// and ask which method of an interface an instance lacks.
pub fn selecting() -> Result<(), Box<dyn Error>> {
    report("inst/methods", || {
        let made = instances(black_box(COUNT), container_with_methods, methods);
        made.map_or(REFUSED, |(_, made)| made)
    })?;
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let orig = container_with_methods(&mut store, pkg).ok_or("no generic type")?;
    let ctxt = new_context(&mut store).ok_or("no context")?;
    let int = Basic::Int.id();
    let instance = expanded(&mut store, ctxt, orig, int).ok_or("no instance")?;
    let pointer = store.types.push(Type::Pointer(instance));
    let wanted = SHAPES.map(|shape| function(&mut store, pkg, shape, (None, int)));
    let wanted: Vec<_> = wanted.into_iter().flatten().collect();
    let iface = new_interface(&mut store, &wanted, &[]).ok_or("no interface")?;
    // The first question makes the methods, as it does in a type check.
    let listed = settled(&mut store, |store| {
        method_set(store, pointer).selections().len()
    });
    if listed != SHAPES.len() {
        return Err("the instance has other methods".into());
    }
    let store = &store;
    report("inst/select", || {
        let wanted = (Some(pkg), black_box("Set"));
        match lookup_field_or_method(store, black_box(pointer), false, wanted) {
            Lookup::Found { index, .. } => index.as_slice().len(),
            Lookup::Ambiguous(_) | Lookup::NeedsPointer | Lookup::Missing => 0,
        }
    })?;
    report("inst/mset", || {
        method_set(store, black_box(pointer)).selections().len()
    })?;
    report("inst/missing", || {
        let missing = missing_method(store, black_box(pointer), black_box(iface), true);
        usize::from(missing.is_some())
    })?;
    Ok(())
}
