//! Whether two types can be one where their type parameters stand
//! for other types: gopls's `unify` in `golang/implementation.go`,
//! which ignores the constraints of the parameters.

use std::collections::HashMap;
use std::mem::discriminant;

use gotypes::{ObjId, ObjKind, Store, Type, TypeId, unalias};

use super::type_of_object;

/// How deep gopls goes before it gives up with a panic.
const DEEPEST: usize = 100;

/// The bindings of type parameters: each parameter to a slot that two
/// parameters can share.
struct Unifier<'s> {
    store: &'s Store,
    bindings: HashMap<TypeId, usize>,
    slots: Vec<Option<TypeId>>,
    depth: usize,
}

/// Whether `x` and `y` unify: gopls's `unify(x, y, nil)`.
#[must_use]
pub fn unify(store: &Store, x: TypeId, y: TypeId) -> bool {
    let mut unifier = Unifier {
        store,
        bindings: HashMap::new(),
        slots: Vec::new(),
        depth: 0,
    };
    unifier.uni(x, y)
}

/// The type arguments of a defined type: an instance's, and none of
/// one that is no instance.
fn targs(store: &Store, named: gotypes::Named) -> &[TypeId] {
    let instance = named.inst.and_then(|inst| store.instances.get(inst));
    instance.map_or(&[][..], |instance| {
        instance.targs.of(&store.types.pools().types)
    })
}

/// The types of the variables of the tuple `typ`, which may be none.
fn vars(store: &Store, typ: Option<TypeId>) -> impl Iterator<Item = Option<TypeId>> + '_ {
    store
        .types
        .vars(typ)
        .iter()
        .map(|&var| type_of_object(store, var))
}

impl Unifier<'_> {
    /// The slot of the type parameter `param`, made where it has none.
    fn binding_for(&mut self, param: TypeId) -> usize {
        let next = self.slots.len();
        let slot = *self.bindings.entry(param).or_insert(next);
        if slot == next {
            self.slots.push(None);
        }
        slot
    }

    /// Binds `slot` to `typ` unless a type parameter of that slot is in
    /// it.
    fn bind(&mut self, slot: usize, typ: TypeId) -> bool {
        let mut params = Vec::new();
        type_params(self.store, typ, &mut params);
        if params
            .iter()
            .any(|param| self.bindings.get(param) == Some(&slot))
        {
            return false;
        }
        if let Some(held) = self.slots.get_mut(slot) {
            *held = Some(typ);
        }
        true
    }

    /// gopls's `uni`.
    fn uni(&mut self, x: TypeId, y: TypeId) -> bool {
        self.depth += 1;
        let unified = self.depth <= DEEPEST && self.uni_at(x, y);
        self.depth -= 1;
        unified
    }

    /// [`Self::uni`] below the check of the depth.
    fn uni_at(&mut self, x: TypeId, y: TypeId) -> bool {
        let store = self.store;
        let (x, y) = (unalias(store, x), unalias(store, y));
        let param = |typ| matches!(store.types.get(typ), Type::TypeParam(_)).then_some(typ);
        let (px, py) = (param(x), param(y));
        if px.is_none() && py.is_none() {
            return self.uni_types(x, y);
        }
        if px == py {
            return true;
        }
        let bx = px.map(|px| self.binding_for(px));
        let by = py.map(|py| self.binding_for(py));
        let held = |slot: Option<usize>, slots: &[Option<TypeId>]| {
            let slot = slot?;
            slots.get(slot).copied().flatten()
        };
        let (hx, hy) = (held(bx, &self.slots), held(by, &self.slots));
        if let (Some(px), Some(by), None, None) = (px, by, hx, hy)
            && bx.is_some()
        {
            // Two parameters that are not bound share a binding.
            self.bindings.insert(px, by);
            return true;
        }
        let (x, y) = (hx.unwrap_or(x), hy.unwrap_or(y));
        match (bx.filter(|_| hx.is_none()), by.filter(|_| hy.is_none())) {
            (Some(slot), _) => self.bind(slot, y),
            (None, Some(slot)) => self.bind(slot, x),
            (None, None) => self.uni(x, y),
        }
    }

    /// Whether two types unify, neither a type parameter.
    fn uni_types(&mut self, x: TypeId, y: TypeId) -> bool {
        let store = self.store;
        let (tx, ty) = (store.types.get(x), store.types.get(y));
        if discriminant(&tx) != discriminant(&ty) {
            return false;
        }
        match (tx, ty) {
            (Type::Array(a), Type::Array(b)) => a.len == b.len && self.uni(a.elem, b.elem),
            (Type::Basic(a), Type::Basic(b)) => a.kind() == b.kind(),
            (Type::Chan(a), Type::Chan(b)) => a.dir == b.dir && self.uni(a.elem, b.elem),
            (Type::Interface(_), Type::Interface(_)) => {
                let count = |typ| gotypes::type_set(store, typ).map_or(0, |set| set.methods.len());
                count(x) == count(y)
            }
            (Type::Map(a), Type::Map(b)) => self.uni(a.key, b.key) && self.uni(a.elem, b.elem),
            (Type::Named(a), Type::Named(b)) => self.named(a, b),
            (Type::Pointer(a), Type::Pointer(b)) | (Type::Slice(a), Type::Slice(b)) => {
                self.uni(a, b)
            }
            (Type::Signature(a), Type::Signature(b)) => {
                let (a, b) = (store.types.signature(a), store.types.signature(b));
                a.variadic == b.variadic
                    && self.tuples(a.params, b.params)
                    && self.tuples(a.results, b.results)
            }
            (Type::Struct(_), Type::Struct(_)) => self.structs(x, y),
            (Type::Tuple(_), Type::Tuple(_)) => self.tuples(Some(x), Some(y)),
            _ => false,
        }
    }

    /// Whether two defined types have one origin and type arguments
    /// that unify.
    fn named(&mut self, x: gotypes::NamedRef, y: gotypes::NamedRef) -> bool {
        let store = self.store;
        let (Some(x), Some(y)) = (store.types.named(x), store.types.named(y)) else {
            return false;
        };
        let (xs, ys) = (targs(store, x), targs(store, y));
        x.obj == y.obj && xs.len() == ys.len() && xs.iter().zip(ys).all(|(&a, &b)| self.uni(a, b))
    }

    /// Whether two tuples, either of which may be none, have as many
    /// variables and their types unify.
    fn tuples(&mut self, x: Option<TypeId>, y: Option<TypeId>) -> bool {
        let store = self.store;
        let (xs, ys): (Vec<_>, Vec<_>) = (vars(store, x).collect(), vars(store, y).collect());
        xs.len() == ys.len()
            && xs.into_iter().zip(ys).all(|pair| match pair {
                (Some(a), Some(b)) => self.uni(a, b),
                _ => false,
            })
    }

    /// Whether two struct types have fields of the same names, tags
    /// and embedding, whose types unify.
    fn structs(&mut self, x: TypeId, y: TypeId) -> bool {
        let store = self.store;
        let (xs, ys) = (fields(store, x), fields(store, y));
        xs.len() == ys.len()
            && xs.into_iter().zip(ys).all(|(a, b)| {
                same_field(store, a, b) && {
                    let typ = |field: Field| type_of_object(store, field.0);
                    typ(a).zip(typ(b)).is_some_and(|(a, b)| self.uni(a, b))
                }
            })
    }
}

/// A field of a struct with its tag.
type Field = (ObjId, Option<gotypes::Name>);

/// The fields of the struct type `typ` with their tags.
fn fields(store: &Store, typ: TypeId) -> Vec<Field> {
    let Type::Struct(shape) = store.types.get(typ) else {
        return Vec::new();
    };
    let tags = shape.tags().of(&store.types.pools().tags);
    let list = shape.fields.of(&store.types.pools().objs);
    let tag = |at: usize| tags.get(at).copied();
    list.iter()
        .enumerate()
        .map(|(at, &field)| (field, tag(at)))
        .collect()
}

/// Whether two fields agree in all but their types: embedding, name,
/// tag, and the package of an unexported name.
fn same_field(store: &Store, (a, tag_a): Field, (b, tag_b): Field) -> bool {
    let (Some(a), Some(b)) = (store.objects.get(a), store.objects.get(b)) else {
        return false;
    };
    let embedded = |kind: ObjKind| matches!(kind, ObjKind::Var { embedded: true, .. });
    let text = |tag: Option<gotypes::Name>| tag.map_or("", |tag| store.names.get(tag));
    embedded(a.kind) == embedded(b.kind)
        && a.name == b.name
        && text(tag_a) == text(tag_b)
        && (store.names.is_exported(a.name) || a.pkg == b.pkg)
}

/// Adds to `params` each type parameter in `typ` that unification
/// looks at: gopls's `typeParams`, for the check that a parameter is
/// not bound to a type that holds it.
fn type_params(store: &Store, typ: TypeId, params: &mut Vec<TypeId>) {
    let typ = unalias(store, typ);
    let mut each = |types: &mut dyn Iterator<Item = TypeId>| {
        for typ in types {
            type_params(store, typ, params);
        }
    };
    match store.types.get(typ) {
        Type::TypeParam(_) => {
            if !params.contains(&typ) {
                params.push(typ);
            }
        }
        Type::Array(array) => type_params(store, array.elem, params),
        Type::Chan(chan) => type_params(store, chan.elem, params),
        Type::Map(map) => each(&mut [map.key, map.elem].into_iter()),
        Type::Pointer(elem) | Type::Slice(elem) => type_params(store, elem, params),
        Type::Named(at) => {
            let Some(named) = store.types.named(at) else {
                return;
            };
            let pool = &store.types.pools().types;
            let list = if named.inst.is_some() {
                targs(store, named)
            } else {
                named.tparams.of(pool)
            };
            each(&mut list.iter().copied());
        }
        Type::Signature(at) => {
            let signature = store.types.signature(at);
            each(&mut vars(store, signature.params).flatten());
            each(&mut vars(store, signature.results).flatten());
        }
        Type::Struct(_) => {
            let fields = fields(store, typ).into_iter();
            each(&mut fields.filter_map(|(field, _)| type_of_object(store, field)));
        }
        Type::Tuple(_) => each(&mut vars(store, Some(typ)).flatten()),
        Type::Basic(_) | Type::Interface(_) | Type::Union(_) | Type::Alias(_) => {}
    }
}
