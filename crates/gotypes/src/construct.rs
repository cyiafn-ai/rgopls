//! The constructors of Go's API that check or change more than the type
//! they make: `NewStruct`, `NewSignatureType`, `NewInterfaceType`,
//! `NewNamed`, `NewAlias`, `NewTypeParam` and what changes them later.

use crate::basic::{Basic, Info};
use crate::compare::{Compare, In};
use crate::declare::name;
use crate::expand::{complete, settled};
use crate::id::{List, ObjId, TypeId, append, extend};
use crate::identical::identical;
use crate::ids::{Ids, order, same_pkg, unordered};
use crate::names::Name;
use crate::object::{Object, VarKind};
use crate::predicates::specific;
use crate::store::Store;
use crate::types::{Alias, Interface, Named, Signature, Type, TypeParam};
use crate::under::{as_named, constraint_interface, unalias, under};

/// Whether two of `fields` that are not blank have one id, which Go's
/// `NewStruct` panics for. `None` for a field of another store.
fn repeats(store: &Store, fields: &[ObjId]) -> Option<bool> {
    let mut met = Ids::with_room(fields.len());
    for &field in fields {
        let object = store.objects.get(field)?;
        if object.name != Name::BLANK && !met.insert(store, Some(object)) {
            return Some(true);
        }
    }
    Some(false)
}

/// Adds the struct type of `fields` with `tags`, as Go's `NewStruct`.
/// `None` where Go panics: two fields of one name, or more tags than
/// fields.
pub fn new_struct(store: &mut Store, fields: &[ObjId], tags: &[Name]) -> Option<TypeId> {
    if repeats(store, fields)? || tags.len() > fields.len() {
        return None;
    }
    Some(store.types.struct_of(fields, tags))
}

/// Gives each type parameter of `list` its place in the list, as Go's
/// `bindTParams`. `None` where Go panics: one of them has a place.
pub fn bind_type_params(store: &mut Store, list: &[TypeId]) -> Option<List<TypeId>> {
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
/// its last parameter is a slice or a string, or a type parameter whose
/// types are slices of one element type, where a string is a slice of
/// bytes.
///
/// Go keeps the first slice it finds, so a type that is no slice passes
/// before the first one and not after it.
fn takes_rest(store: &Store, signature: Signature) -> bool {
    let last = store.types.vars(signature.params).last();
    let Some(typ) = last.and_then(|&last| store.objects.get(last)?.typ) else {
        return false;
    };
    let set = specific(&mut Compare::new(store), In::plain(typ));
    let types = set.map_or_else(
        || vec![typ],
        |set| set.terms.terms().iter().map(|term| term.at.typ).collect(),
    );
    let mut found = None;
    for typ in types {
        let elem = match under(store, typ).map(|under| store.types.get(under)) {
            Some(Type::Slice(elem)) => Some(elem),
            Some(Type::Basic(basic)) if basic.info().any(Info::STRING) => Some(Basic::Byte.id()),
            Some(_) | None => None,
        };
        match (found, elem) {
            (None, _) => found = elem,
            (Some(first), Some(elem)) if identical(store, first, elem) => {}
            (Some(_), _) => return false,
        }
    }
    found.is_some()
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
    if signature.variadic && !settled(store, |store| takes_rest(store, signature)) {
        return None;
    }
    if !recv_tparams.is_empty() && signature.recv.is_none() {
        return None;
    }
    let rparams = bind_type_params(store, recv_tparams)?;
    let tparams = bind_type_params(store, tparams)?;
    Some(store.types.push_signature(Signature {
        tparams,
        rparams,
        ..signature
    }))
}

/// Adds the interface type of `methods` and `embeddeds`, as Go's
/// `NewInterfaceType`.
///
/// A method without a receiver gets the interface for one, and the
/// methods are sorted. Without methods and embedded types it is the empty
/// interface of the universe. `None` where Go panics: a method has no
/// function type, or two cannot be ordered.
pub fn new_interface(store: &mut Store, methods: &[ObjId], embeddeds: &[TypeId]) -> Option<TypeId> {
    if methods.is_empty() && embeddeds.is_empty() {
        return Some(store.universe.empty_interface);
    }
    let signed = |&method: &ObjId| {
        let typ = store.objects.get(method).and_then(|method| method.typ);
        matches!(
            typ.map(|typ| store.types.get(typ)),
            Some(Type::Signature(_))
        )
    };
    let mut sorted = methods.to_vec();
    sorted.sort_by(|&a, &b| order(store, a, b));
    if !methods.iter().all(signed) || unordered(store, &sorted, |&method| method) {
        return None;
    }
    let interface = store.types.push_interface(Interface::EMPTY);
    for &method in methods {
        give_receiver(store, method, interface);
    }
    fill(store, interface, &sorted, embeddeds);
    Some(interface)
}

/// Gives the interface type `interface`, which was added without
/// anything, the methods `methods` and the embedded types `embeddeds`.
///
/// It is the end of `interfaceType` in Go's checker, for an interface
/// that its methods name as their receiver before it has them. The
/// methods are sorted as Go sorts them, and two of one name stay
/// in their order, which is Go's order for up to 12 methods. Nothing
/// may have asked for the type set of the interface before.
pub fn fill_interface(
    store: &mut Store,
    interface: TypeId,
    methods: &mut [ObjId],
    embeddeds: &[TypeId],
) {
    methods.sort_by(|&a, &b| order(store, a, b));
    fill(store, interface, methods, embeddeds);
}

/// Gives the interface type `interface` the methods `sorted` and the
/// embedded types `embeddeds`.
fn fill(store: &mut Store, interface: TypeId, sorted: &[ObjId], embeddeds: &[TypeId]) {
    let pools = store.types.pools_mut();
    let methods = append(&mut pools.objs, sorted);
    let embeddeds = append(&mut pools.types, embeddeds);
    if let Type::Interface(at) = store.types.get(interface)
        && let Some(interface) = store.types.interface_mut(at)
    {
        interface.methods = methods;
        interface.embeddeds = embeddeds;
    }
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
pub fn declare(store: &mut Store, obj: ObjId, typ: TypeId) {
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
        methods,
        ..Named::of(obj, underlying)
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

/// Adds the method `method` to the defined type `named` unless it has one
/// of that name, as Go's `Named.AddMethod`.
///
/// `false` where Go panics: `named` is no defined type, an instance, or
/// of another package than the method.
pub fn add_method(store: &mut Store, named: TypeId, method: ObjId) -> bool {
    let Type::Named(at) = store.types.get(named) else {
        return false;
    };
    let Some(Named {
        obj,
        methods,
        inst: None,
        ..
    }) = store.types.named(at)
    else {
        return false;
    };
    let pkg = |obj| store.objects.get(obj)?.pkg;
    if !same_pkg(store, pkg(obj), pkg(method)) {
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
    if !matches!(node, Type::Named(_) | Type::Alias(_) | Type::Signature(_)) {
        return false;
    }
    let Some(list) = bind_type_params(store, tparams) else {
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
    if let Type::Signature(at) = node
        && let Some(signature) = store.types.signature_mut(at)
    {
        signature.tparams = list;
    }
    true
}

/// Adds the alias that `obj` declares for `rhs`, as Go's `NewAlias`.
pub fn new_alias(store: &mut Store, obj: ObjId, rhs: TypeId) -> TypeId {
    let actual = unalias(store, rhs);
    let alias = store.types.push_alias(Alias::of(obj, rhs, actual));
    declare(store, obj, alias);
    alias
}

/// Adds the type parameter that `obj` declares, as Go's `NewTypeParam`.
/// `None` where Go panics: the type set of the constraint cannot be
/// computed.
pub fn new_type_param(store: &mut Store, obj: ObjId, constraint: Option<TypeId>) -> Option<TypeId> {
    let new = TypeParam {
        obj,
        index: TypeParam::UNBOUND,
        bound: None,
        checked: false,
    };
    let param = store.types.push(Type::TypeParam(new));
    declare(store, obj, param);
    constraint
        .is_none_or(|bound| constrain(store, param, new, bound))
        .then_some(param)
}

/// Sets the constraint of the type parameter `param`, as Go's
/// `TypeParam.SetConstraint`. `false` where Go panics: `param` is no
/// type parameter, or the type set of `bound` cannot be computed.
pub fn set_constraint(store: &mut Store, param: TypeId, bound: TypeId) -> bool {
    let Type::TypeParam(old) = store.types.get(param) else {
        return false;
    };
    constrain(store, param, old, bound)
}

/// Gives the type parameter `param`, which was `old`, the constraint
/// `bound` and computes its type set, as Go's `TypeParam.iface`.
/// `false` where Go panics.
///
/// A constraint whose underlying type is no interface is put in an
/// implicit one: `[P int]` means `[P interface{int}]`.
fn constrain(store: &mut Store, param: TypeId, old: TypeParam, bound: TypeId) -> bool {
    let implicit = if interface_of(store, bound).is_none() {
        implicit_interface(store, bound)
    } else {
        None
    };
    let bound = implicit.unwrap_or(bound);
    let new = TypeParam {
        bound: Some(bound),
        ..old
    };
    store.types.set(param, Type::TypeParam(new));
    interface_of(store, bound).is_none_or(|interface| complete(store, interface))
}

/// The interface of the constraint `bound`, behind an instance too.
fn interface_of(store: &mut Store, bound: TypeId) -> Option<TypeId> {
    settled(store, |store| constraint_interface(store, bound))
}

/// The implicit interface of the one type `bound`.
fn implicit_interface(store: &mut Store, bound: TypeId) -> Option<TypeId> {
    let wrapped = new_interface(store, &[], &[bound])?;
    // Go computes its type set with the checker of the type
    // parameter, which hears what is found.
    let live = store.instances.checker().is_some();
    if let Type::Interface(at) = store.types.get(wrapped)
        && let Some(interface) = store.types.interface_mut(at)
    {
        interface.implicit = true;
        interface.live = live;
    }
    Some(wrapped)
}
