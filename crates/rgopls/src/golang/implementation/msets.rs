//! gopls's `cache/methodsets`: the method sets of types as its index
//! of a package keeps them, and the search of a package for the types
//! whose method sets relate to one.
//!
//! The index compares methods by their ids and fingerprints rather
//! than by their types.

use gotypes::{
    MethodSet, ObjId, ObjKind, PkgId, Store, Type, TypeId, as_named, is_alias, is_interface,
    method_set, pointer_method_set,
};

use super::fingerprint::{Print, encode, matches};
use super::{Relation, type_of_object};

/// The id of a method, Go's `Id`: its name, and for an unexported
/// one the path of its package, `_` where it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MethodId<'s> {
    path: Option<&'s str>,
    name: &'s str,
}

/// The id of the method `obj`.
#[must_use]
pub fn method_id(store: &Store, obj: ObjId) -> Option<MethodId<'_>> {
    let object = store.objects.get(obj)?;
    let name = store.names.get(object.name);
    if store.names.is_exported(object.name) {
        return Some(MethodId { path: None, name });
    }
    let path = object.pkg.and_then(|pkg| store.packages.get(pkg));
    let path = path
        .map(|pkg| store.names.get(pkg.path))
        .filter(|path| !path.is_empty());
    Some(MethodId {
        path: Some(path.unwrap_or("_")),
        name,
    })
}

/// A type, or a pointer to it: gopls's `EnsurePointer` without a
/// pointer type made in a store that is shared.
#[derive(Clone, Copy, Debug)]
pub struct Ensured {
    /// The type.
    pub typ: TypeId,
    /// Whether it stands for a pointer to `typ`.
    pub pointer: bool,
}

/// `typ`, or a pointer to it for a defined type that is no interface,
/// which may have more methods: gopls's `EnsurePointer`.
#[must_use]
pub fn ensure_pointer(store: &Store, typ: TypeId) -> Ensured {
    Ensured {
        typ,
        pointer: as_named(store, typ).is_some() && !is_interface(store, typ),
    }
}

/// The method set of `ensured`, as Go's `NewMethodSet`.
#[must_use]
pub fn methods(store: &Store, ensured: Ensured) -> MethodSet {
    if ensured.pointer {
        pointer_method_set(store, ensured.typ)
    } else {
        method_set(store, ensured.typ)
    }
}

/// Whether the function `obj` has type parameters of its own, which
/// keeps a method out of the satisfaction of interfaces.
#[must_use]
pub fn is_generic_method(store: &Store, obj: ObjId) -> bool {
    let typ = type_of_object(store, obj).map(|typ| store.types.get(typ));
    let Some(Type::Signature(at)) = typ else {
        return false;
    };
    !store.types.signature(at).tparams.is_empty()
}

/// One method as the index keeps it.
#[derive(Debug)]
pub struct Entry<'s> {
    /// Its id.
    pub id: MethodId<'s>,
    /// The fingerprint of its signature.
    pub print: Print<'s>,
    /// The function.
    pub obj: ObjId,
}

/// The method set of a type as the index keeps it: gopls's
/// `gobMethodSet`.
#[derive(Debug)]
pub struct SetInfo<'s> {
    /// Whether the type is an interface.
    pub interface: bool,
    /// The methods but those with type parameters of their own, in
    /// the order of their ids.
    pub methods: Vec<Entry<'s>>,
}

/// The method set of `typ` or of a pointer to it: gopls's
/// `methodSetInfo`.
#[must_use]
pub fn info(store: &Store, typ: TypeId) -> SetInfo<'_> {
    let set = methods(store, ensure_pointer(store, typ));
    let methods = set.selections().iter().filter_map(|selection| {
        let obj = selection.obj;
        if is_generic_method(store, obj) {
            return None;
        }
        Some(Entry {
            id: method_id(store, obj)?,
            print: encode(store, type_of_object(store, obj)?),
            obj,
        })
    });
    SetInfo {
        interface: is_interface(store, typ),
        methods: methods.collect(),
    }
}

/// Whether `x` implements the interface `y`: each method of `y` has
/// one of its id in `x` whose fingerprint matches. gopls's
/// `methodsets.implements`.
fn implements(x: &SetInfo<'_>, y: &SetInfo<'_>) -> bool {
    if !y.interface {
        return false;
    }
    y.methods.iter().all(|wanted| {
        let found = x.methods.iter().find(|method| method.id == wanted.id);
        found.is_some_and(|method| matches(&method.print, &wanted.print))
    })
}

/// Whether `candidate` relates to `key` in a way of `want`: is a
/// subtype of it with [`Relation::SUBTYPE`], or a supertype with
/// [`Relation::SUPERTYPE`].
#[must_use]
pub fn related(key: &SetInfo<'_>, candidate: &SetInfo<'_>, want: Relation) -> bool {
    (want.has(Relation::SUBTYPE) && implements(candidate, key))
        || (want.has(Relation::SUPERTYPE) && implements(key, candidate))
}

/// What the search of a package finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A type, by its name.
    Type(ObjId),
    /// The method of a type.
    Method(ObjId),
}

/// The types of the package scope of `pkg` whose method sets relate to
/// `key` in a way of `want`: gopls's `Index.Search`.
///
/// Aliases are left out. With `method` the answer is their methods of
/// that id; the method of `error`, which has no package, has no place.
#[must_use]
pub fn search(
    store: &Store,
    pkg: PkgId,
    key: &SetInfo<'_>,
    want: Relation,
    method: Option<MethodId<'_>>,
) -> Vec<Hit> {
    let Some(scope) = store.packages.get(pkg).map(|pkg| pkg.scope) else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for obj in store.scopes.objects(scope) {
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let (ObjKind::TypeName, Some(typ)) = (object.kind, object.typ) else {
            continue;
        };
        if is_alias(store, obj) {
            continue;
        }
        let candidate = info(store, typ);
        if candidate.methods.is_empty() || !related(key, &candidate, want) {
            continue;
        }
        let Some(method) = method else {
            hits.push(Hit::Type(obj));
            continue;
        };
        let found = candidate.methods.iter().find(|entry| entry.id == method);
        hits.extend(found.map(|entry| Hit::Method(entry.obj)));
    }
    hits
}
