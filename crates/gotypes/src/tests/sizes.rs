//! What is observed of a type for `size` and of a compiler and an
//! architecture for `sizesfor`, and the sizes that the records do not
//! reach.

use gosyntax::ast::Pos;

use super::machine::Machine;
use crate::{Basic, ObjId, Object, Sizes, Store, Type, TypeId, new_struct, under};

/// The compilers and architectures that a `size` record asks.
const LAYOUTS: [[&str; 2]; 5] = [
    ["gc", "amd64"],
    ["gc", "386"],
    ["gccgo", "arm"],
    ["gccgo", "m68k"],
    ["gccgo", "amd64"],
];

/// A number, or `!` where Go panics.
fn number(answer: Option<i64>) -> String {
    answer.map_or_else(|| "!".to_owned(), |number| number.to_string())
}

/// The fields of the struct that `typ` is under its names.
fn fields(store: &Store, typ: TypeId) -> Option<&[ObjId]> {
    match store.types.get(under(store, typ)?) {
        Type::Struct(strukt) => Some(strukt.fields.of(&store.types.pools().objs)),
        Type::Basic(_)
        | Type::Array(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Tuple(_)
        | Type::Signature(_)
        | Type::Union(_)
        | Type::Interface(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Named(_)
        | Type::Alias(_)
        | Type::TypeParam(_) => None,
    }
}

/// The answer of a `size` record: the alignment and the size of `typ`
/// for each of the layouts, and of a struct the offsets of its fields.
pub fn of_type(machine: &Machine, typ: TypeId) -> String {
    let store = &machine.store;
    let fields = fields(store, typ);
    let parts = LAYOUTS.map(|[compiler, arch]| {
        let Some(sizes) = Sizes::of(compiler, arch) else {
            return "nil".to_owned();
        };
        let mut part = number(sizes.alignof(store, typ));
        part.push('/');
        part.push_str(&number(sizes.sizeof(store, typ)));
        if let Some(fields) = fields {
            let offsets = sizes.offsetsof(store, fields).map_or_else(
                || "!".to_owned(),
                |offsets| {
                    offsets
                        .iter()
                        .map(i64::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                },
            );
            part.push('/');
            part.push_str(&offsets);
        }
        part
    });
    parts.join(" ")
}

/// A struct of an `int64` and an `int8`, which the gc compiler rounds
/// up.
fn rounded(store: &mut Store) -> Option<TypeId> {
    let [first, second] = ["a", "b"].map(|name| store.names.intern(name));
    let fields = [(first, Basic::Int64), (second, Basic::Int8)].map(|(name, basic)| {
        let field = Object::field(Pos::NONE, None, name, false);
        store.objects.push(field.of(Some(basic.id())))
    });
    new_struct(store, &fields, &[])
}

/// The answer of a `sizesfor` record: the size of a word, the largest
/// alignment up to 8, and the size of a struct that the gc compiler
/// rounds up.
pub fn of_compiler(program: &str) -> Option<String> {
    let (compiler, arch) = program.split_once(' ')?;
    let Some(sizes) = Sizes::of(compiler, arch) else {
        return Some("nil".to_owned());
    };
    let mut store = Store::new();
    let rounded = rounded(&mut store)?;
    let word = sizes.sizeof(&store, Basic::Uintptr.id())?;
    let align = sizes.alignof(&store, Basic::Int64.id())?;
    let size = sizes.sizeof(&store, rounded)?;
    Some(format!("{word} {align} {size}"))
}

#[test]
fn go_measures_for_the_gc_compiler_on_amd64_when_it_is_told_nothing() {
    assert_eq!(Some(Sizes::DEFAULT), Sizes::of("gc", "amd64"));
    assert_eq!(Sizes::of("", "amd64"), None);
}
