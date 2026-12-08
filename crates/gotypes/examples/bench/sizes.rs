//! The cases of `size/`: what a struct measures.

use std::error::Error;
use std::hint::black_box;

use gotypes::{Array, Basic, Len, PkgId, Sizes, Store, Type, TypeId};
use stopwatch::report;

use super::{REFUSED, named_over, package, record, strukt};

/// A struct of seven fields of different sizes and of `last`.
fn mixed(store: &mut Store, pkg: PkgId, last: TypeId) -> Option<TypeId> {
    let int = Basic::Int.id();
    let any = store.objects.get(store.universe.any)?.typ?;
    let array = Type::Array(Array {
        elem: Basic::Int32.id(),
        len: Len::new(4),
    });
    let made = [Type::Slice(int), array, Type::Pointer(int)].map(|typ| store.types.push(typ));
    let [slice, array, pointer] = made;
    let basics = [Basic::Bool, Basic::Int64, Basic::String].map(Basic::id);
    let [bool, int64, string] = basics;
    let types = [bool, int64, string, slice, array, pointer, any, last];
    record(store, pkg, types)
}

/// A size as the work of a case.
fn bytes(answer: Option<i64>) -> usize {
    let size = answer.and_then(|size| usize::try_from(size).ok());
    size.unwrap_or(REFUSED)
}

/// The cases that measure a type: a struct of eight `int`, one of
/// fields of different sizes, that one four deep in its last field, and
/// the same with a defined type at each level.
pub fn measuring() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let ints = strukt(&mut store, pkg).ok_or("no struct")?;
    let flat = mixed(&mut store, pkg, Basic::Int8.id()).ok_or("no struct")?;
    let nested = (0..3).try_fold(flat, |inner, _| mixed(&mut store, pkg, inner));
    let nested = nested.ok_or("no struct")?;
    let defined = (0..3).try_fold(flat, |inner, _| {
        let inner = named_over(&mut store, pkg, "N", inner)?;
        mixed(&mut store, pkg, inner)
    });
    let defined = defined.ok_or("no defined type")?;
    let (store, sizes) = (&store, Sizes::DEFAULT);
    let cases = [
        ("size/struct", ints),
        ("size/mixed", flat),
        ("size/nested", nested),
        ("size/defined", defined),
    ];
    for (name, typ) in cases {
        report(name, || bytes(sizes.sizeof(store, black_box(typ))))?;
    }
    report("size/align", || {
        bytes(sizes.alignof(store, black_box(nested)))
    })?;
    let Type::Struct(outer) = store.types.get(nested) else {
        return Err("no struct".into());
    };
    let fields = outer.fields.of(&store.types.pools().objs);
    report("size/offsets", || {
        let offsets = sizes.offsetsof(store, black_box(fields));
        bytes(offsets.and_then(|offsets| offsets.last().copied()))
    })?;
    Ok(())
}
