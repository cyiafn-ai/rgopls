//! The cases of `member/`, `mset/` and `missing/`: what a selector
//! `x.f` and an assignment to an interface ask of a type.

use std::error::Error;
use std::hint::black_box;

use gosyntax::ast::Pos;
use gotypes::{
    Lookup, Object, PkgId, Signature, Store, TypeId, lookup_field_or_method, method_set,
    missing_method, new_interface, new_signature, new_struct,
};
use stopwatch::report;

use super::{methods, named, named_over, package, strukt, with_methods};

/// The defined type `text` over a struct whose one field embeds
/// `inner`, which is the defined type `embeds`.
fn around(
    store: &mut Store,
    pkg: PkgId,
    [text, embeds]: [&str; 2],
    inner: TypeId,
) -> Option<TypeId> {
    let name = store.names.intern(embeds);
    let field = Object::field(Pos::NONE, Some(pkg), name, true);
    let field = store.objects.push(field.of(Some(inner)));
    let fields = new_struct(store, &[field], &[])?;
    named_over(store, pkg, text, fields)
}

/// The types the cases ask.
struct Asked {
    /// A struct of the eight fields `f0` to `f7`.
    fields: TypeId,
    /// A defined type over `int` with the five methods `m0` to `m4`.
    defined: TypeId,
    /// A defined struct that reaches the fields and the methods through
    /// three embedded fields.
    outer: TypeId,
    /// An interface of the five methods.
    iface: TypeId,
}

/// Makes the types the cases ask.
fn asked(store: &mut Store, pkg: PkgId) -> Option<Asked> {
    let plain = new_signature(store, Signature::EMPTY, &[], &[])?;
    let fields = strukt(store, pkg)?;
    let defined = named(store, pkg, "T", plain)?;
    let base = named_over(store, pkg, "D0", fields)?;
    let base = with_methods(store, pkg, base, plain);
    let names = [["D1", "D0"], ["D2", "D1"], ["D3", "D2"]];
    let outer = names
        .into_iter()
        .try_fold(base, |inner, pair| around(store, pkg, pair, inner))?;
    let five = methods(store, pkg, plain);
    let iface = new_interface(store, &five, &[])?;
    Some(Asked {
        fields,
        defined,
        outer,
        iface,
    })
}

/// The cases that select a field or a method, list the methods of a
/// type and ask which method of an interface a type lacks.
pub fn selecting() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let asked = asked(&mut store, pkg).ok_or("no type")?;
    let store = &store;
    let cases = [
        ("member/field", asked.fields, "f7"),
        ("member/method", asked.defined, "m4"),
        ("member/embedded", asked.outer, "f7"),
        ("member/promoted", asked.outer, "m4"),
        ("member/miss", asked.outer, "none"),
    ];
    for (name, typ, text) in cases {
        report(name, || {
            let wanted = (Some(pkg), black_box(text));
            match lookup_field_or_method(store, black_box(typ), false, wanted) {
                Lookup::Found { index, .. } => index.as_slice().len(),
                Lookup::Ambiguous(_) | Lookup::NeedsPointer | Lookup::Missing => 0,
            }
        })?;
    }
    for (name, typ) in [
        ("mset/named", asked.defined),
        ("mset/embedded", asked.outer),
    ] {
        report(name, || {
            method_set(store, black_box(typ)).selections().len()
        })?;
    }
    let lacking = [
        ("missing/none", asked.defined),
        ("missing/promoted", asked.outer),
        ("missing/all", asked.fields),
    ];
    for (name, typ) in lacking {
        report(name, || {
            let missing = missing_method(store, black_box(typ), black_box(asked.iface), true);
            usize::from(missing.is_some())
        })?;
    }
    Ok(())
}
