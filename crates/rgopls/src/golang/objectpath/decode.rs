//! The object a path names in a package: `objectpath.Object` of
//! x/tools, the reverse of [`super::of`].

use gotypes::{ObjId, PkgId, Store, Type, TypeId, type_set, unalias, under};

/// Where a step of the decoding is: at an object or at a type.
#[derive(Clone, Copy, Debug)]
enum At {
    /// An object, with its type for the next step.
    Object(ObjId),
    /// A type.
    Type(TypeId),
}

/// The object that `path`, which [`super::of`] wrote, names in the
/// package `pkg`: Go's `objectpath.Object`.
///
/// Nothing where Go has an error that such a path can meet: a name
/// the package scope lacks or a step that does not fit the type it is
/// taken from. Such a path has no `r` step, to a type parameter of a
/// receiver, because `of` declines the methods of generic types.
#[must_use]
pub fn object(store: &Store, pkg: PkgId, path: &str) -> Option<ObjId> {
    let (name, mut suffix) = path.find('.').map_or((path, ""), |dot| path.split_at(dot));
    let scope = store.packages.get(pkg)?.scope;
    let mut at = At::Object(store.scopes.lookup(scope, store.names.find(name)?)?);
    while let Some(code) = suffix.chars().next() {
        suffix = suffix.get(1..)?;
        let numbered = matches!(code, 'A' | 'F' | 'M' | 'T');
        let digits = suffix.bytes().take_while(u8::is_ascii_digit).count();
        let index = if numbered {
            let (numerals, rest) = suffix.split_at(digits);
            suffix = rest;
            Some(numerals.parse::<usize>().ok()?)
        } else {
            None
        };
        at = step(store, at, code, index)?;
    }
    match at {
        At::Object(obj) => Some(obj),
        At::Type(_) => None,
    }
}

/// Where the step `code`, with its number `index`, leads from `at`:
/// from an object, where the step is `.`, to its type.
fn step(store: &Store, at: At, code: char, index: Option<usize>) -> Option<At> {
    match at {
        At::Object(obj) => Some(At::Type(store.objects.get(obj)?.typ?)),
        At::Type(typ) => from_type(store, unalias(store, typ), code, index.unwrap_or(0)),
    }
}

/// Where the step `code` leads from the type `typ`, which is no
/// alias: to a type, or to the object at `index`.
fn from_type(store: &Store, typ: TypeId, code: char, index: usize) -> Option<At> {
    let types = &store.types;
    let pools = types.pools();
    let nth = |list: &[ObjId]| list.get(index).copied().map(At::Object);
    let nth_type = |list: gotypes::List<TypeId>| list.of(&pools.types).get(index).copied();
    match (code, types.get(typ)) {
        ('E', Type::Pointer(elem) | Type::Slice(elem)) => Some(At::Type(elem)),
        ('E', Type::Array(array)) => Some(At::Type(array.elem)),
        ('E', Type::Chan(chan)) => Some(At::Type(chan.elem)),
        ('E', Type::Map(map)) => Some(At::Type(map.elem)),
        ('K', Type::Map(map)) => Some(At::Type(map.key)),
        ('P', Type::Signature(at)) => types.signature(at).params.map(At::Type),
        ('R', Type::Signature(at)) => types.signature(at).results.map(At::Type),
        ('U', Type::Named(_)) => under(store, typ).map(At::Type),
        // Go takes the right side of what is no alias any more: the
        // step leaves the type as it is.
        ('a', _) => Some(At::Type(typ)),
        ('T', Type::Named(at)) => nth_type(types.named_at(at)?.tparams).map(At::Type),
        ('T', Type::Signature(at)) => nth_type(types.signature(at).tparams).map(At::Type),
        ('C', Type::TypeParam(param)) => param.bound.map(At::Type),
        ('A', Type::Tuple(vars)) => nth(vars.of(&pools.objs)),
        ('F', Type::Struct(fields)) => nth(fields.fields.of(&pools.objs)),
        ('M', Type::Named(at)) => nth(types.named_at(at)?.methods.of(&pools.objs)),
        ('M', Type::Interface(_)) => {
            let set = type_set(store, typ)?;
            set.methods.get(index).map(|method| At::Object(method.obj))
        }
        ('O', Type::Named(at)) => Some(At::Object(types.named_at(at)?.obj)),
        ('O', Type::TypeParam(param)) => Some(At::Object(param.obj)),
        _ => None,
    }
}
