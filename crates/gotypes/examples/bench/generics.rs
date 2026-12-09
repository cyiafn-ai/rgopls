//! The cases of `inst/`: what a use `G[T]` of a generic type asks.

use std::error::Error;
use std::hint::black_box;

use gotypes::{
    Array, Basic, CtxId, Len, Map, PkgId, Qualifier, Signature, Store, Type, TypeId, VarKind,
    identical, instantiate, new_context, new_named, new_signature, set_type_params, set_underlying,
    settled, type_string, under,
};
use stopwatch::report;

use super::{COUNT, REFUSED, declares, package, record, type_param, var};

/// The generic type `G[P any]` over a struct of eight fields: a `P`, a
/// `[]P`, a `map[string]P`, a `*G[P]` and four `int`.
fn container(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let obj = declares(store, pkg, "G");
    let generic = new_named(store, obj, None, &[])?;
    let param = type_param(store, pkg, "P")?;
    if !set_type_params(store, generic, &[param]) {
        return None;
    }
    let itself = instantiate(store, None, generic, &[param])?;
    let map = Type::Map(Map {
        key: Basic::String.id(),
        elem: param,
    });
    let made = [Type::Slice(param), map, Type::Pointer(itself)].map(|typ| store.types.push(typ));
    let [slice, map, pointer] = made;
    let int = Basic::Int.id();
    let fields = record(store, pkg, [param, slice, map, pointer, int, int, int, int])?;
    set_underlying(store, generic, fields).then_some(generic)
}

/// The generic function type `func[P any](a P, b []P) P`.
fn function(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let param = type_param(store, pkg, "P")?;
    let slice = store.types.push(Type::Slice(param));
    let params = [
        var(store, VarKind::Param, "a", param),
        var(store, VarKind::Param, "b", slice),
    ];
    let results = [var(store, VarKind::Result, "", param)];
    let signature = Signature {
        params: store.types.tuple(&params),
        results: store.types.tuple(&results),
        ..Signature::EMPTY
    };
    new_signature(store, signature, &[], &[param])
}

/// `[len]int`, a type argument that no other length has.
fn argument(store: &mut Store, len: usize) -> TypeId {
    let len = Len::new(i64::try_from(len).unwrap_or(0));
    store.types.push(Type::Array(Array {
        elem: Basic::Int.id(),
        len,
    }))
}

/// The instance of `orig` with `targ` in `ctxt`, with its underlying
/// type.
fn expanded(store: &mut Store, ctxt: CtxId, orig: TypeId, targ: TypeId) -> Option<TypeId> {
    let made = instantiate(store, Some(ctxt), orig, &[targ])?;
    settled(store, |store| under(store, made))?;
    Some(made)
}

/// A store with `count` instances of `G` or of the function type, each
/// with a type argument of its own in one context, and how many it made.
pub fn instances(count: usize, function_type: bool) -> Option<(Store, usize)> {
    let (mut store, pkg, _) = package()?;
    let orig = if function_type {
        function(&mut store, pkg)?
    } else {
        container(&mut store, pkg)?
    };
    let ctxt = new_context(&mut store)?;
    let made = |len| {
        let targ = argument(&mut store, len);
        expanded(&mut store, ctxt, orig, targ)
    };
    let made = (0..count).filter_map(made).count();
    Some((store, made))
}

/// The cases that make an instance, find one again, compare two and
/// write one.
pub fn instantiating() -> Result<(), Box<dyn Error>> {
    let work = |made: Option<(Store, usize)>| made.map_or(REFUSED, |(_, made)| made);
    report("inst/make", || work(instances(black_box(COUNT), false)))?;
    report("inst/func", || work(instances(black_box(COUNT), true)))?;
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let orig = container(&mut store, pkg).ok_or("no generic type")?;
    let int = Basic::Int.id();
    let mut one = || {
        let ctxt = new_context(&mut store)?;
        expanded(&mut store, ctxt, orig, int).map(|made| (ctxt, made))
    };
    let ((ctxt, first), (_, second)) = one().zip(one()).ok_or("no instance")?;
    report("inst/found", || {
        let again = instantiate(&mut store, Some(ctxt), black_box(orig), &[int]);
        usize::from(again == Some(first))
    })?;
    let store = &store;
    report("inst/identical", || {
        usize::from(identical(store, black_box(first), black_box(second)))
    })?;
    report("inst/text", || {
        type_string(store, Some(black_box(first)), Qualifier::Path).len()
    })?;
    Ok(())
}
