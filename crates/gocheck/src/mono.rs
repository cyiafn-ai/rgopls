//! Instances that would need instances of themselves without end:
//! Go's `mono.go`.
//!
//! Each type argument that names a type parameter is an edge between
//! two type parameters, heavier when the argument wraps the parameter
//! in another type. A ring of edges that has weight is a generic type
//! that no finite set of instances serves.
//!
//! A defined type is a vertex too when it is declared inside a generic
//! function: it stands for the type parameters in scope where it is
//! declared, which each are an edge to it.

use std::collections::HashMap;

use gosyntax::ast::Pos;
use gotypes::{
    BuildMix, Env, ObjKind, Qualifier, Scope, Type, TypeId, instance_of, is_alias, type_string,
    unalias,
};

use crate::ask::type_set;
use crate::built::Unchecked;
use crate::checker::Checker;
use crate::code::Code;
use crate::report::{Span, at_obj, report};

/// A type parameter, or a defined type declared inside a generic
/// function, and the heaviest way to it that is known.
#[derive(Clone, Copy, Debug)]
struct Vertex {
    /// The weight of that way.
    weight: usize,
    /// The last edge of that way.
    pre: usize,
    /// How many edges that way has.
    len: usize,
    /// The type parameter or the defined type.
    param: TypeId,
}

/// A type argument `typ`, written at `at`, that gives the type
/// parameter `dst` a type that names the type parameter `src`.
#[derive(Clone, Copy, Debug)]
struct Edge {
    dst: usize,
    src: usize,
    /// 0 when the argument is the type parameter itself.
    weight: usize,
    at: Pos,
    typ: TypeId,
}

/// The type parameters of a package and how its instances hand them
/// to each other: Go's `monoGraph`.
#[derive(Debug, Default)]
pub struct Mono {
    vertices: Vec<Vertex>,
    edges: Vec<Edge>,
    /// The vertex of each type parameter, and of each local defined
    /// type that has one.
    places: HashMap<TypeId, usize, BuildMix>,
    /// Whether a defined type of the package has a vertex, for those
    /// asked about: Go's `nameIdx` with -1.
    named: HashMap<TypeId, Option<usize>, BuildMix>,
    /// The type parameter of a generic type that each type parameter
    /// of a receiver stands for, and of a generic method each new one
    /// of a method of an instance: Go's `canon`.
    canon: HashMap<TypeId, TypeId, BuildMix>,
}

impl Mono {
    /// The vertex of the type parameter `param`, a new one the first
    /// time: Go's `typeParamVertex`.
    fn vertex(&mut self, param: TypeId) -> usize {
        let param = self.canon.get(&param).copied().unwrap_or(param);
        let vertices = &mut self.vertices;
        *self.places.entry(param).or_insert_with(|| {
            vertices.push(Vertex {
                weight: 0,
                pre: 0,
                len: 0,
                param,
            });
            vertices.len() - 1
        })
    }

    /// Notes that the type parameter `recv` of a receiver stands for
    /// the type parameter `base` of its base type: Go's
    /// `recordCanon`.
    pub fn record_canon(&mut self, recv: TypeId, base: TypeId) {
        self.canon.insert(recv, base);
    }

    /// The last edge of the heaviest way to the vertex `v`.
    fn pre(&self, v: usize) -> Option<Edge> {
        self.edges.get(self.vertices.get(v)?.pre).copied()
    }

    /// Makes each way as heavy as the edges allow, and gives a vertex
    /// on a ring that has weight, if there is one: the loop of Go's
    /// `monomorph`.
    fn heavy_ring(&mut self) -> Option<usize> {
        loop {
            if let Relaxed::Ring(v) = self.pass()? {
                return Some(v);
            }
        }
    }

    /// Goes over every edge once: a ring that one of them closes,
    /// or whether any way got heavier.
    fn pass(&mut self) -> Option<Relaxed> {
        let mut any = None;
        for at in 0..self.edges.len() {
            let relaxed = self.relax(at);
            if matches!(relaxed, Some(Relaxed::Ring(_))) {
                return relaxed;
            }
            any = any.or(relaxed);
        }
        any
    }

    /// Makes the way to the end of the edge `at` the one through the
    /// edge, if that is heavier than the way known so far. A way of
    /// as many edges as there are vertices goes around a ring.
    fn relax(&mut self, at: usize) -> Option<Relaxed> {
        let edge = self.edges.get(at)?;
        let src = *self.vertices.get(edge.src)?;
        let count = self.vertices.len();
        let dst = self.vertices.get_mut(edge.dst)?;
        let weight = src.weight + edge.weight;
        if weight <= dst.weight {
            return None;
        }
        dst.pre = at;
        dst.len = src.len + 1;
        if dst.len == count {
            return Some(Relaxed::Ring(edge.dst));
        }
        dst.weight = weight;
        Some(Relaxed::Heavier)
    }
}

/// What an edge did to the way to its end.
#[derive(Clone, Copy, Debug)]
enum Relaxed {
    /// The way is heavier now.
    Heavier,
    /// The way goes around a ring of weight, on which this vertex is.
    Ring(usize),
}

/// Notes that the type parameter `param` of this package is given the
/// type argument `targ`, written at `at`: Go's `assign`.
pub fn assign(check: &mut Checker<'_>, at: Pos, param: TypeId, targ: TypeId) {
    let Type::TypeParam(declared) = check.store.types.get(param) else {
        return;
    };
    let pkg = check
        .store
        .objects
        .get(declared.obj)
        .and_then(|obj| obj.pkg);
    if pkg != Some(check.pkg) {
        return;
    }
    let canons = check.store.instances.take_canons();
    check.mono.canon.extend(canons);
    let mut todo = vec![targ];
    while let Some(typ) = todo.pop() {
        let typ = unalias(check.store, typ);
        let node = check.store.types.get(typ);
        if matches!(node, Type::Named(_)) {
            let orig = instance_of(check.store, typ).map_or(typ, |instance| instance.orig);
            if let Some(src) = local_named_vertex(check, orig) {
                let dst = check.mono.vertex(param);
                check.mono.edges.push(Edge {
                    dst,
                    src,
                    weight: usize::from(typ != targ),
                    at,
                    typ: targ,
                });
            }
        }
        if matches!(node, Type::TypeParam(_)) {
            let src = check.mono.vertex(typ);
            let dst = check.mono.vertex(param);
            check.mono.edges.push(Edge {
                dst,
                src,
                weight: usize::from(typ != targ),
                at,
                typ: targ,
            });
        } else {
            parts(check, typ, node, &mut todo);
        }
    }
}

/// The vertex of the defined type `orig` of this package if it is
/// declared inside a generic function, with an edge to it from each
/// type parameter in scope before it: Go's `localNamedVertex`.
fn local_named_vertex(check: &mut Checker<'_>, orig: TypeId) -> Option<usize> {
    let obj = check.store.types.defined(orig)?.obj;
    let object = *check.store.objects.get(obj)?;
    if object.pkg != Some(check.pkg) || object.parent == Some(check.scope) {
        return None;
    }
    if let Some(&known) = check.mono.named.get(&orig) {
        return known;
    }
    let mut found = None;
    let mut scope = object.parent;
    while let Some(at) = scope.filter(|&at| at != check.scope) {
        let ambient: Vec<TypeId> = check
            .store
            .scopes
            .objects(at)
            .filter_map(|elem| {
                let elem_object = check.store.objects.get(elem)?;
                let typ = elem_object.typ?;
                let tparam = elem_object.kind == ObjKind::TypeName
                    && !is_alias(check.store, elem)
                    && elem_object.pos < object.pos
                    && matches!(check.store.types.get(typ), Type::TypeParam(_));
                tparam.then_some(typ)
            })
            .collect();
        for tparam in ambient {
            let dst = *found.get_or_insert_with(|| {
                let vertices = &mut check.mono.vertices;
                vertices.push(Vertex {
                    weight: 0,
                    pre: 0,
                    len: 0,
                    param: orig,
                });
                vertices.len() - 1
            });
            let src = check.mono.vertex(tparam);
            check.mono.edges.push(Edge {
                dst,
                src,
                weight: 1,
                at: object.pos,
                typ: tparam,
            });
        }
        scope = check.store.scopes.get(at).and_then(Scope::parent);
    }
    check.mono.named.insert(orig, found);
    found
}

/// Puts the types that `typ`, which is `node`, is made of on `todo`,
/// the last first: the walk of Go's `assign`. Go panics for a type
/// that no type argument has.
fn parts(check: &mut Checker<'_>, typ: TypeId, node: Type, todo: &mut Vec<TypeId>) {
    let from = todo.len();
    let store = &*check.store;
    let pools = store.types.pools();
    let typed = |objs: &[gotypes::ObjId], todo: &mut Vec<TypeId>| {
        let types = objs.iter().filter_map(|&obj| store.objects.get(obj)?.typ);
        todo.extend(types);
    };
    match node {
        Type::Basic(_) | Type::TypeParam(_) => {}
        Type::Named(_) => {
            let targs = instance_of(store, typ).map(|instance| instance.targs);
            todo.extend(targs.map_or(&[][..], |targs| targs.of(&pools.types)));
        }
        Type::Array(array) => todo.push(array.elem),
        Type::Chan(chan) => todo.push(chan.elem),
        Type::Pointer(elem) | Type::Slice(elem) => todo.push(elem),
        Type::Map(map) => todo.extend([map.key, map.elem]),
        Type::Signature(sig) => {
            let sig = store.types.signature(sig);
            typed(store.types.vars(sig.params), todo);
            typed(store.types.vars(sig.results), todo);
        }
        Type::Struct(fields) => typed(fields.fields.of(&pools.objs), todo),
        Type::Interface(_) => methods(check, typ, todo),
        Type::Tuple(_) | Type::Union(_) | Type::Alias(_) => check.store.types.stick(),
    }
    if let Some(added) = todo.get_mut(from..) {
        added.reverse();
    }
}

/// Puts the types of the methods of the interface `typ` on `todo`,
/// which computes its type set.
fn methods(check: &mut Checker<'_>, typ: TypeId, todo: &mut Vec<TypeId>) {
    let mut plain = true;
    if type_set(check.store, typ).is_some()
        && let Some(set) = gotypes::type_set(check.store, typ)
    {
        plain = set.methods.iter().all(|method| method.env == Env::NONE);
        let objs = set.methods.iter().map(|method| method.obj);
        let types = objs.filter_map(|obj| check.store.objects.get(obj)?.typ);
        todo.extend(types);
    }
    if !plain {
        check.decline(Unchecked::Syntax);
    }
}

/// Reports a generic type of the package that an instance hands a
/// type made of its own type parameter, so that the instances never
/// end: Go's `monomorph`, which looks only at a package without an
/// error.
pub fn monomorph(check: &mut Checker<'_>) {
    if !check.errors.is_empty() {
        return;
    }
    let Some(mut v) = check.mono.heavy_ring() else {
        return;
    };
    // Go's `reportInstanceLoop`: back along the heaviest ways until
    // a vertex comes again, which is where the ring starts.
    let mono = &check.mono;
    let mut stack = Vec::new();
    let mut seen = vec![false; mono.vertices.len()];
    while let Some(met) = seen.get_mut(v).filter(|met| !**met) {
        *met = true;
        stack.push(v);
        v = mono.pre(v).map_or(v, |edge| edge.src);
    }
    let start = stack.iter().position(|&on| on == v).unwrap_or_default();
    let object = |v: usize| {
        let param = mono.vertices.get(v).map(|vertex| vertex.param)?;
        if let Type::TypeParam(param) = check.store.types.get(param) {
            Some(param.obj)
        } else {
            check.store.types.defined(param).map(|named| named.obj)
        }
    };
    let first = object(v).map_or(Span::at(Pos::NONE), |obj| at_obj(check, obj));
    let mut lines = vec![(first, "instantiation cycle:".to_owned())];
    let relative = Qualifier::RelativeTo(check.pkg);
    for &v in stack.get(start..).unwrap_or_default() {
        let Some(edge) = mono.pre(v) else {
            continue;
        };
        let name = object(edge.dst).map_or("", |obj| check.name_of(obj));
        let typ = type_string(check.store, Some(edge.typ), relative);
        let named = mono.vertices.get(edge.dst).map(|vertex| vertex.param);
        let how =
            if named.is_some_and(|named| matches!(check.store.types.get(named), Type::Named(_))) {
                "implicitly parameterized by"
            } else {
                "instantiated as"
            };
        let line = format!("{name} {how} {typ}");
        lines.push((Span::at(edge.at), line));
    }
    report(check, Code::InvalidInstanceCycle, false, &lines);
}
