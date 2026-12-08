//! The constructors of Go's API that check or change more than the type
//! they make: `NewStruct`, `NewSignatureType`, `NewInterfaceType`,
//! `NewNamed`, `NewAlias`, `NewTypeParam` and what changes them later.

use std::cmp::Ordering;
use std::collections::HashSet;

use gosyntax::token::is_exported;

use crate::basic::Info;
use crate::declare::{id, name, path};
use crate::id::{List, ObjId, TypeId, append, extend};
use crate::names::Name;
use crate::object::{Object, VarKind};
use crate::store::Store;
use crate::types::{Alias, Interface, Named, Signature, Struct, Type, TypeParam};
use crate::under::{as_named, constraint_interface, unalias, under};

/// How many fields are compared each with each. More are sorted first.
const FEW: usize = 16;

/// Whether a key is twice in `keys`.
fn twice(keys: &mut [[Name; 2]]) -> bool {
    if keys.len() > FEW {
        keys.sort_unstable();
        return keys.windows(2).any(|pair| pair.first() == pair.last());
    }
    let later = |from| keys.get(from..).unwrap_or_default();
    keys.iter()
        .zip(1..)
        .any(|(key, next)| later(next).contains(key))
}

/// Whether two of `fields` that are not blank have one [`id`], which Go's
/// `NewStruct` panics for. `None` for a field of another store.
///
/// The path of the package and the name make a key that stands for the
/// id. Only a dot in a name can make two ids equal whose keys differ, as
/// `P.x` and the `x` of package `P` are: then the ids are compared as
/// texts.
fn repeats(store: &Store, fields: &[ObjId]) -> Option<bool> {
    let mut keys = Vec::with_capacity(fields.len());
    let mut dotted = false;
    for &field in fields {
        let object = store.objects.get(field)?;
        if object.name == Name::BLANK {
            continue;
        }
        let text = store.names.get(object.name);
        dotted |= text.contains('.');
        let path = if is_exported(text) {
            Name::EMPTY
        } else {
            let pkg = object.pkg.and_then(|pkg| store.packages.get(pkg));
            pkg.map_or(Name::BLANK, |pkg| pkg.path.max(Name::BLANK))
        };
        keys.push([path, object.name]);
    }
    if !dotted {
        return Some(twice(&mut keys));
    }
    let mut seen = HashSet::new();
    let ids = fields.iter().filter_map(|&field| {
        let object = store.objects.get(field)?;
        let text = store.names.get(object.name);
        (text != "_").then(|| id(store, object.pkg, text))
    });
    Some(!ids.into_iter().all(|id| seen.insert(id)))
}

/// Adds the struct type of `fields` with `tags`, as Go's `NewStruct`.
/// `None` where Go panics: two fields of one name, or more tags than
/// fields.
pub fn new_struct(store: &mut Store, fields: &[ObjId], tags: &[Name]) -> Option<TypeId> {
    if repeats(store, fields)? || tags.len() > fields.len() {
        return None;
    }
    let pools = store.types.pools_mut();
    let fields = append(&mut pools.objs, fields);
    let tags = if tags.iter().all(|&tag| tag == Name::EMPTY) {
        0
    } else {
        let mut all = tags.to_vec();
        all.resize(fields.len(), Name::EMPTY);
        let list = append(&mut pools.tags, &all);
        list.first()
            .checked_add(1)
            .filter(|_| !list.is_empty())
            .unwrap_or_default()
    };
    Some(store.types.push(Type::Struct(Struct { fields, tags })))
}

/// Gives each type parameter of `list` its place in the list, as Go's
/// `bindTParams`. `None` where Go panics: one of them has a place.
fn bind(store: &mut Store, list: &[TypeId]) -> Option<List<TypeId>> {
    for (&typ, index) in list.iter().zip(0..) {
        let Type::TypeParam(param) = store.types.get(typ) else {
            return None;
        };
        if param.index != TypeParam::UNBOUND {
            return None;
        }
        store
            .types
            .set(typ, Type::TypeParam(TypeParam { index, ..param }));
    }
    Some(append(&mut store.types.pools_mut().types, list))
}

/// Whether `signature` may be variadic, as Go's `NewSignatureType` asks:
/// its last parameter is a slice or a string.
///
/// Go also takes a type parameter whose types are all one slice type.
/// That needs type sets, which are not built yet: here it is refused.
fn takes_rest(store: &Store, signature: Signature) -> bool {
    let last = store.types.vars(signature.params).last();
    let typ = last.and_then(|&last| store.objects.get(last)?.typ);
    let Some(typ) = typ.filter(|&typ| !matches!(store.types.get(typ), Type::TypeParam(_))) else {
        return false;
    };
    match under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Slice(_)) => true,
        Some(Type::Basic(basic)) => basic.info().any(Info::STRING),
        Some(_) | None => false,
    }
}

/// Adds a function type, as Go's `NewSignatureType`: `signature` without
/// type parameters, and the type parameters to bind to it.
///
/// `None` where Go panics: a variadic signature whose last parameter is
/// no slice and no string, type parameters of a receiver that is not
/// there, or a type parameter that is bound already.
pub fn new_signature(
    store: &mut Store,
    signature: Signature,
    recv_tparams: &[TypeId],
    tparams: &[TypeId],
) -> Option<TypeId> {
    if signature.variadic && !takes_rest(store, signature) {
        return None;
    }
    if !recv_tparams.is_empty() && signature.recv.is_none() {
        return None;
    }
    let rparams = bind(store, recv_tparams)?;
    let tparams = bind(store, tparams)?;
    Some(store.types.push_signature(Signature {
        tparams,
        rparams,
        ..signature
    }))
}

/// Orders two methods as Go's `compareFunc`: exported names first, then
/// by name, then by the path of the package.
fn by_name(store: &Store, a: ObjId, b: ObjId) -> Ordering {
    let key = |obj: ObjId| {
        let text = name(store, obj);
        let exported = is_exported(text);
        let pkg = store.objects.get(obj).and_then(|object| object.pkg);
        let path = if exported {
            ""
        } else {
            pkg.map_or("", |pkg| path(store, pkg))
        };
        (!exported, text, path)
    };
    key(a).cmp(&key(b))
}

/// Adds the interface type of `methods` and `embeddeds`, as Go's
/// `NewInterfaceType`.
///
/// A method without a receiver gets the interface for one, and the
/// methods are sorted. Without methods and embedded types it is the empty
/// interface of the universe.
pub fn new_interface(store: &mut Store, methods: &[ObjId], embeddeds: &[TypeId]) -> TypeId {
    if methods.is_empty() && embeddeds.is_empty() {
        return store.universe.empty_interface;
    }
    let interface = store.types.push_interface(Interface::EMPTY);
    for &method in methods {
        give_receiver(store, method, interface);
    }
    let mut sorted = methods.to_vec();
    sorted.sort_by(|&a, &b| by_name(store, a, b));
    let pools = store.types.pools_mut();
    let filled = Interface {
        methods: append(&mut pools.objs, &sorted),
        embeddeds: append(&mut pools.types, embeddeds),
        implicit: false,
    };
    if let Type::Interface(at) = store.types.get(interface)
        && let Some(interface) = store.types.interface_mut(at)
    {
        *interface = filled;
    }
    interface
}

/// Gives the method `method` a receiver of the type `typ` if it has none.
fn give_receiver(store: &mut Store, method: ObjId, typ: TypeId) {
    let Some(object) = store.objects.get(method).copied() else {
        return;
    };
    let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) else {
        return;
    };
    if store.types.signature(at).recv.is_some() {
        return;
    }
    let recv = Object::var(VarKind::Recv, object.pos, object.pkg, Name::EMPTY).of(Some(typ));
    let recv = store.objects.push(recv);
    if let Some(signature) = store.types.signature_mut(at) {
        signature.recv = Some(recv);
    }
}

/// Makes `typ` the type of `obj` if it has none, as the constructors of
/// Go's declared types do.
fn declare(store: &mut Store, obj: ObjId, typ: TypeId) {
    if let Some(object) = store.objects.get_mut(obj)
        && object.typ.is_none()
    {
        object.typ = Some(typ);
    }
}

/// Adds the defined type that `obj` declares, as Go's `NewNamed`. Without
/// an underlying type, give it one with [`set_underlying`]. `None` where
/// Go panics: `underlying` is a defined type.
pub fn new_named(
    store: &mut Store,
    obj: ObjId,
    underlying: Option<TypeId>,
    methods: &[ObjId],
) -> Option<TypeId> {
    if underlying.is_some_and(|typ| as_named(store, typ).is_some()) {
        return None;
    }
    let methods = append(&mut store.types.pools_mut().objs, methods);
    let named = store.types.push_named(Named {
        obj,
        underlying,
        tparams: List::EMPTY,
        methods,
    });
    declare(store, obj, named);
    Some(named)
}

/// Sets the underlying type of the defined type `named`, as Go's
/// `Named.SetUnderlying`. `false` where Go panics: `underlying` is a
/// defined type, or `named` is none.
pub fn set_underlying(store: &mut Store, named: TypeId, underlying: TypeId) -> bool {
    if as_named(store, underlying).is_some() {
        return false;
    }
    let Type::Named(at) = store.types.get(named) else {
        return false;
    };
    store.types.named_mut(at).is_some_and(|named| {
        named.underlying = Some(underlying);
        true
    })
}

/// Whether two objects are of one package, as Go's `samePkg`: the same
/// package, or two with one path.
fn same_pkg(store: &Store, a: ObjId, b: ObjId) -> bool {
    let pkg = |obj| store.objects.get(obj)?.pkg;
    let path = |pkg| store.packages.get(pkg).map(|pkg| pkg.path);
    pkg(a).map(path) == pkg(b).map(path)
}

/// Adds the method `method` to the defined type `named` unless it has one
/// of that name, as Go's `Named.AddMethod`. `false` where Go panics:
/// `named` is no defined type, or of another package than the method.
pub fn add_method(store: &mut Store, named: TypeId, method: ObjId) -> bool {
    let Type::Named(at) = store.types.get(named) else {
        return false;
    };
    let Some(Named { obj, methods, .. }) = store.types.named(at) else {
        return false;
    };
    if !same_pkg(store, obj, method) {
        return false;
    }
    let text = name(store, method);
    let has = |&other: &ObjId| name(store, other) == text;
    if text != "_" && methods.of(&store.types.pools().objs).iter().any(has) {
        return true;
    }
    let methods = extend(&mut store.types.pools_mut().objs, methods, method);
    if let Some(named) = store.types.named_mut(at) {
        named.methods = methods;
    }
    true
}

/// Sets the type parameters of the defined type or alias `typ`, as Go's
/// `SetTypeParams`. `false` where Go panics, and for another type.
pub fn set_type_params(store: &mut Store, typ: TypeId, tparams: &[TypeId]) -> bool {
    let node = store.types.get(typ);
    if !matches!(node, Type::Named(_) | Type::Alias(_)) {
        return false;
    }
    let Some(list) = bind(store, tparams) else {
        return false;
    };
    if let Type::Named(at) = node
        && let Some(named) = store.types.named_mut(at)
    {
        named.tparams = list;
    }
    if let Type::Alias(at) = node
        && let Some(alias) = store.types.alias_mut(at)
    {
        alias.tparams = list;
    }
    true
}

/// Adds the alias that `obj` declares for `rhs`, as Go's `NewAlias`.
pub fn new_alias(store: &mut Store, obj: ObjId, rhs: TypeId) -> TypeId {
    let alias = store.types.push_alias(Alias {
        obj,
        rhs,
        actual: unalias(store, rhs),
        tparams: List::EMPTY,
    });
    declare(store, obj, alias);
    alias
}

/// Adds the type parameter that `obj` declares, as Go's `NewTypeParam`.
pub fn new_type_param(store: &mut Store, obj: ObjId, constraint: Option<TypeId>) -> TypeId {
    let param = store.types.push(Type::TypeParam(TypeParam {
        obj,
        index: TypeParam::UNBOUND,
        bound: constraint,
    }));
    declare(store, obj, param);
    if constraint.is_some() {
        wrap_bound(store, param);
    }
    param
}

/// Sets the constraint of the type parameter `param`, as Go's
/// `TypeParam.SetConstraint`.
pub fn set_constraint(store: &mut Store, param: TypeId, bound: TypeId) {
    if let Type::TypeParam(old) = store.types.get(param) {
        let new = TypeParam {
            bound: Some(bound),
            ..old
        };
        store.types.set(param, Type::TypeParam(new));
        wrap_bound(store, param);
    }
}

/// Puts the constraint of `param` in an implicit interface when its
/// underlying type is none, as Go's `TypeParam.iface` does: `[P int]`
/// means `[P interface{int}]`.
fn wrap_bound(store: &mut Store, param: TypeId) {
    let Type::TypeParam(old) = store.types.get(param) else {
        return;
    };
    let Some(bound) = old.bound else {
        return;
    };
    if constraint_interface(store, bound).is_some() {
        return;
    }
    let wrapped = new_interface(store, &[], &[bound]);
    if let Type::Interface(at) = store.types.get(wrapped)
        && let Some(interface) = store.types.interface_mut(at)
    {
        interface.implicit = true;
    }
    let new = TypeParam {
        bound: Some(wrapped),
        ..old
    };
    store.types.set(param, Type::TypeParam(new));
}
