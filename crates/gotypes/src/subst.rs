//! Putting types in place of type parameters, which makes new types:
//! Go's `subst.go`.

use crate::basic::Basic;
use crate::construct::new_type_param;
use crate::expand::complete;
use crate::id::{CtxId, List, ObjId, TypeId, append};
use crate::instantiate::{alias_instance, instance};
use crate::object::{ObjKind, Object};
use crate::store::Store;
use crate::tparams::type_params;
use crate::types::{Array, Chan, Interface, Map, Places, Signature, Struct, Term, Type, TypeParam};

/// One substitution: Go's `subster`.
pub struct Subst<'a> {
    /// Where the types are, and where the new ones go.
    store: &'a mut Store,
    /// Each type parameter and what stands for it: Go's `substMap`.
    map: Vec<(TypeId, TypeId)>,
    /// The instance that is being expanded.
    expanding: Option<TypeId>,
    /// The context that finds the instances this makes.
    ctxt: CtxId,
    /// Whether Go panics: something has no type.
    broken: bool,
    /// Type parameters that stand for themselves, as those do that
    /// Go's map gives for themselves: a type is walked for them, and
    /// a function type whose own they are keeps them.
    same: &'a [TypeId],
    /// Whether an interface that this makes gets its type set only
    /// when that is asked for, as Go leaves it to a checker.
    lazy: bool,
}

/// What a list becomes: none when no item changed, as Go's `substList`.
fn changed<T: Copy + PartialEq>(list: &[T], mut each: impl FnMut(T) -> T) -> Option<Vec<T>> {
    let mut out: Option<Vec<T>> = None;
    for (index, &item) in list.iter().enumerate() {
        let new = each(item);
        if new != item {
            let out = out.get_or_insert_with(|| list.to_vec());
            if let Some(slot) = out.get_mut(index) {
                *slot = new;
            }
        }
    }
    out
}

impl<'a> Subst<'a> {
    /// A substitution of `targs` for `tparams`, which are as many.
    pub fn new(
        store: &'a mut Store,
        (tparams, targs): (&[TypeId], &[TypeId]),
        expanding: Option<TypeId>,
        ctxt: CtxId,
    ) -> Self {
        let map = tparams.iter().copied().zip(targs.iter().copied());
        Self::of(store, map.collect(), expanding, ctxt)
    }

    /// A substitution of the second of each pair of `map` for the
    /// first. Of two pairs for one type parameter the earlier counts.
    pub const fn of(
        store: &'a mut Store,
        map: Vec<(TypeId, TypeId)>,
        expanding: Option<TypeId>,
        ctxt: CtxId,
    ) -> Self {
        Self {
            store,
            map,
            expanding,
            ctxt,
            broken: false,
            same: &[],
            lazy: false,
        }
    }

    /// The same substitution as a checker makes it for a call with the
    /// type parameters `same`. They are in its map, each for itself,
    /// so a type is walked also where no other pair is: the walk
    /// finds what has no type and makes the invalid type of a generic
    /// type without type arguments. And an interface that it makes
    /// has no type set until one is asked for, so one that Go cannot
    /// compute is no failure here.
    pub const fn for_call(mut self, same: &'a [TypeId]) -> Self {
        self.same = same;
        self.lazy = true;
        self
    }

    /// Whether Go panics in what was substituted so far.
    pub const fn broken(&self) -> bool {
        self.broken
    }

    /// What stands for the type parameter `param`: itself when nothing
    /// does.
    fn lookup(&self, param: TypeId) -> TypeId {
        let found = self.map.iter().find(|&&(from, _)| from == param);
        found.map_or(param, |&(_, to)| to)
    }

    /// `typ` with the type arguments in place, as Go's `subst`: `typ`
    /// itself when nothing changes.
    pub fn typ(&mut self, typ: TypeId) -> TypeId {
        if self.map.is_empty() && self.same.is_empty() {
            return typ;
        }
        let new = match self.store.types.get(typ) {
            Type::Basic(_) => None,
            Type::TypeParam(_) => Some(self.lookup(typ)),
            Type::Array(array) => self.one(array.elem, |elem| Type::Array(Array { elem, ..array })),
            Type::Slice(elem) => self.one(elem, Type::Slice),
            Type::Pointer(base) => self.one(base, Type::Pointer),
            Type::Map(map) => {
                let (key, elem) = (self.typ(map.key), self.typ(map.elem));
                let new = Type::Map(Map { key, elem });
                ((key, elem) != (map.key, map.elem)).then(|| self.store.types.push(new))
            }
            Type::Chan(chan) => self.one(chan.elem, |elem| Type::Chan(Chan { elem, ..chan })),
            Type::Struct(strukt) => {
                let fields = strukt.fields.of(&self.store.types.pools().objs).to_vec();
                changed(&fields, |field| self.member(field)).map(|fields| {
                    let fields = append(&mut self.store.types.pools_mut().objs, &fields);
                    let new = Struct { fields, ..strukt };
                    self.store.types.push(Type::Struct(new))
                })
            }
            Type::Tuple(_) => self.tuple(Some(typ)),
            Type::Union(terms) => {
                let terms = terms.of(&self.store.types.pools().terms).to_vec();
                let term = |term: Term| Term {
                    typ: self.typ(term.typ),
                    ..term
                };
                changed(&terms, term).map(|terms| self.store.types.union(&terms))
            }
            Type::Signature(at) => self.signature(self.store.types.signature(at)),
            Type::Interface(at) => self.interface(typ, self.store.types.interface(at)),
            Type::Named(at) => {
                let inst = self.store.types.named(at).and_then(|named| named.inst);
                let inst = inst.and_then(|inst| self.store.instances.get(inst));
                let orig = inst.map_or(typ, |inst| inst.orig);
                let targs = inst.map_or(List::EMPTY, |inst| inst.targs);
                self.declared(orig, targs, instance)
            }
            Type::Alias(at) => {
                let alias = self.store.types.alias(at);
                let orig = alias.and_then(|alias| alias.orig).unwrap_or(typ);
                let targs = alias.map_or(List::EMPTY, |alias| alias.targs);
                self.declared(orig, targs, alias_instance)
            }
        };
        new.unwrap_or(typ)
    }

    /// A type around one other type.
    fn one(&mut self, elem: TypeId, around: impl FnOnce(TypeId) -> Type) -> Option<TypeId> {
        let new = self.typ(elem);
        (new != elem).then(|| self.store.types.push(around(new)))
    }

    /// An instance of the generic type `orig` whose type arguments
    /// change, and the invalid type for a generic type that has not as
    /// many type arguments as type parameters.
    fn declared(&mut self, orig: TypeId, targs: List<TypeId>, make: Make) -> Option<TypeId> {
        let count = type_params(self.store, orig).len();
        if count == 0 {
            return None;
        }
        if targs.len() != count {
            return Some(Basic::Invalid.id());
        }
        let targs = targs.of(&self.store.types.pools().types).to_vec();
        let targs = changed(&targs, |targ| self.typ(targ))?;
        let instance = make(self.store, (orig, &targs), self.expanding, self.ctxt);
        self.broken |= instance.is_none();
        instance
    }

    /// The variable or function `obj` with its type substituted: a new
    /// one that remembers the one it is from, or `obj` itself.
    fn member(&mut self, obj: ObjId) -> ObjId {
        let Some(object) = self.store.objects.get(obj).copied() else {
            return obj;
        };
        let Some(typ) = object.typ else {
            // Go asks the type of nothing what it is.
            self.broken = true;
            return obj;
        };
        let new = self.typ(typ);
        if new == typ {
            return obj;
        }
        copy_of(self.store, (obj, object), new)
    }

    /// The tuple `tuple` with the types of its variables substituted.
    fn tuple(&mut self, tuple: Option<TypeId>) -> Option<TypeId> {
        let vars = self.store.types.vars(tuple).to_vec();
        let vars = changed(&vars, |var| self.member(var))?;
        self.store.types.tuple(&vars)
    }

    /// A function type keeps its receiver. One with type parameters of
    /// its own that are not the ones being replaced gets new ones.
    fn signature(&mut self, signature: Signature) -> Option<TypeId> {
        let mark = self.map.len();
        let pool = &self.store.types.pools().types;
        let old = signature.tparams.of(pool).to_vec();
        let mapped = |first| self.map.iter().any(|(from, _)| from == first);
        let bound = |first| self.same.contains(first) || mapped(first);
        let tparams = if old.first().is_some_and(|first| !bound(first)) {
            self.fresh(&old)
        } else {
            signature.tparams
        };
        let params = self.tuple(signature.params);
        let results = self.tuple(signature.results);
        self.map.truncate(mark);
        if params.is_none() && results.is_none() && tparams == signature.tparams {
            return None;
        }
        let new = Signature {
            params: params.or(signature.params),
            results: results.or(signature.results),
            tparams,
            scope: None,
            ..signature
        };
        Some(self.store.types.push_signature(new))
    }

    /// New type parameters for `old`, which stand for them from here on,
    /// with the constraints substituted.
    fn fresh(&mut self, old: &[TypeId]) -> List<TypeId> {
        let mut new = Vec::with_capacity(old.len());
        for &param in old {
            let Type::TypeParam(was) = self.store.types.get(param) else {
                continue;
            };
            let name = self.store.objects.get(was.obj).copied();
            let name = name.map(|name| Object::type_name(name.pos, name.pkg, name.name));
            let obj = name.map(|name| self.store.objects.push(name));
            let made = obj.and_then(|obj| new_type_param(self.store, obj, None));
            let Some((obj, made)) = obj.zip(made) else {
                continue;
            };
            // Go's `NewTypeParam` makes it with no checker.
            let fresh = TypeParam {
                obj,
                checked: false,
                ..was
            };
            self.map.push((param, made));
            self.store.instances.note_canon(made, param);
            new.push((made, fresh));
        }
        for &(made, fresh) in &new {
            // Go substitutes in a constraint that is not there.
            self.broken |= fresh.bound.is_none();
            let bound = fresh.bound.map(|bound| self.typ(bound));
            let bound = Type::TypeParam(TypeParam { bound, ..fresh });
            self.store.types.set(made, bound);
        }
        let new: Vec<TypeId> = new.into_iter().map(|(made, _)| made).collect();
        append(&mut self.store.types.pools_mut().types, &new)
    }

    /// An interface whose methods or embedded types change is a new one,
    /// and the methods that had the old one for a receiver get the new.
    fn interface(&mut self, typ: TypeId, interface: Interface) -> Option<TypeId> {
        let pools = self.store.types.pools();
        let methods = interface.methods.of(&pools.objs).to_vec();
        let embeddeds = interface.embeddeds.of(&pools.types).to_vec();
        let new_methods = changed(&methods, |method| self.member(method));
        let new_embeddeds = changed(&embeddeds, |embedded| self.typ(embedded));
        if new_methods.is_none() && new_embeddeds.is_none() {
            return None;
        }
        let mut methods = new_methods.unwrap_or(methods);
        let embeddeds = new_embeddeds.map_or(interface.embeddeds, |embeddeds| {
            append(&mut self.store.types.pools_mut().types, &embeddeds)
        });
        // A checker that is at work makes the interface its own and
        // computes the type set when it cleans up. Without one Go
        // computes the set at once.
        let live = self.store.instances.checker().is_some();
        let new = self.store.types.push_interface(Interface {
            embeddeds,
            live,
            ..interface
        });
        if interface.places == Places::Present {
            self.store.types.place_as(new, typ);
        }
        self.store.instances.needs_cleanup(new);
        replace_receivers(self.store, &mut methods, typ, new);
        let methods = append(&mut self.store.types.pools_mut().objs, &methods);
        set_methods(self.store, new, methods);
        self.broken |= !self.lazy && !live && !complete(self.store, new);
        Some(new)
    }
}

/// How an instance of a generic type is made.
type Make = fn(&mut Store, (TypeId, &[TypeId]), Option<TypeId>, CtxId) -> Option<TypeId>;

/// The kind of a copy of the variable or function `object`, which
/// remembers the one it was first copied from: `from`, or what that
/// was copied from.
fn remembering(object: &Object, from: ObjId) -> ObjKind {
    match object.kind {
        ObjKind::Var {
            kind,
            embedded,
            origin,
        } => ObjKind::Var {
            kind,
            embedded,
            origin: origin.or(Some(from)),
        },
        ObjKind::Func {
            has_ptr_recv,
            origin,
        } => ObjKind::Func {
            has_ptr_recv,
            origin: origin.or(Some(from)),
        },
        other @ (ObjKind::PkgName { .. }
        | ObjKind::Const(_)
        | ObjKind::TypeName
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil) => other,
    }
}

/// A copy of the variable or function `obj` with the type `typ`, which
/// remembers what it was copied from: Go's `cloneVar` and `cloneFunc`.
pub fn copy_of(store: &mut Store, (obj, object): (ObjId, Object), typ: TypeId) -> ObjId {
    let kind = remembering(&object, obj);
    store.objects.push(Object { kind, ..object }.of(Some(typ)))
}

/// Sets the methods of the interface `interface`.
pub fn set_methods(store: &mut Store, interface: TypeId, methods: List<ObjId>) {
    if let Type::Interface(at) = store.types.get(interface)
        && let Some(interface) = store.types.interface_mut(at)
    {
        interface.methods = methods;
    }
}

/// Gives each of `methods` whose receiver has the type `old` a copy with
/// a receiver of the type `new`, as Go's `replaceRecvType`. Whether one
/// had.
pub fn replace_receivers(
    store: &mut Store,
    methods: &mut [ObjId],
    old: TypeId,
    new: TypeId,
) -> bool {
    let mut copied = false;
    for method in methods {
        let Some(object) = store.objects.get(*method).copied() else {
            continue;
        };
        let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) else {
            continue;
        };
        let signature = store.types.signature(at);
        let Some(old_recv) = signature.recv else {
            continue;
        };
        let recv = store.objects.get(old_recv).copied();
        let Some(recv) = recv.filter(|recv| recv.typ == Some(old)) else {
            continue;
        };
        let recv = copy_of(store, (old_recv, recv), new);
        let typ = store.types.push_signature(Signature {
            recv: Some(recv),
            ..signature
        });
        *method = copy_of(store, (*method, object), typ);
        copied = true;
    }
    copied
}

/// New type parameters for `tparams`, and `types` with them in place,
/// as Go's `renameTParams`.
///
/// A checker renames before it infers, so
/// that the type parameters of a function that calls itself are not
/// the ones it solves for. Each new one has the name, package, place
/// and index of the old one, and its constraint with the new ones in
/// place. `None` where Go panics.
pub fn rename_tparams(
    store: &mut Store,
    ctxt: CtxId,
    tparams: &[TypeId],
    types: &mut [TypeId],
) -> Option<Vec<TypeId>> {
    if tparams.is_empty() {
        return Some(Vec::new());
    }
    let mut subst = Subst::of(store, Vec::new(), None, ctxt).for_call(&[]);
    let renamed = subst.fresh(tparams);
    for typ in types.iter_mut() {
        *typ = subst.typ(*typ);
    }
    let broken = subst.broken();
    (!broken).then(|| renamed.of(&store.types.pools().types).to_vec())
}

/// `typ` with each of `targs` in place of its type parameter of
/// `tparams`, as Go's `subst` while it expands `expanding`. `None`
/// where Go panics.
pub fn substitute(
    store: &mut Store,
    (tparams, targs): (&[TypeId], &[TypeId]),
    expanding: Option<TypeId>,
    ctxt: CtxId,
    typ: TypeId,
) -> Option<TypeId> {
    let mut subst = Subst::new(store, (tparams, targs), expanding, ctxt);
    let new = subst.typ(typ);
    (!subst.broken()).then_some(new)
}
