//! Whether two types are identical: Go's `comparer.identical`.

use crate::compare::{Compare, Env, In};
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::ids::{same_id, same_pkg};
use crate::instantiate::instance_of;
use crate::names::Name;
use crate::store::Store;
use crate::terms::equal;
use crate::types::{Named, Signature, Struct, Type};
use crate::typeset::union_set;

/// Two interfaces that are being compared, and those around them.
///
/// Only an interface can be inside itself without a defined type on the
/// way, as the result of a method. A pair that is met again is equal:
/// had it differed, the comparison would have ended.
#[derive(Clone, Copy)]
pub struct Pair<'a> {
    /// The first interface and where it is read.
    pub x: (IfaceRef, Env),
    /// The second.
    pub y: (IfaceRef, Env),
    /// The pair this one is inside.
    pub around: Option<&'a Self>,
}

impl Pair<'_> {
    /// Whether the pair is inside the same pair, either way round.
    pub fn met(&self) -> bool {
        let mut around = self.around;
        while let Some(pair) = around {
            if (pair.x == self.x && pair.y == self.y) || (pair.x == self.y && pair.y == self.x) {
                return true;
            }
            around = pair.around;
        }
        false
    }
}

/// How one comparison goes.
#[derive(Clone, Copy)]
struct How<'a> {
    /// Whether the tags of struct fields are compared.
    tags: bool,
    around: Option<&'a Pair<'a>>,
}

/// Whether two types are identical, as Go's `Identical`. None is Go's
/// nil.
pub fn same(cx: &mut Compare<'_>, x: Option<In>, y: Option<In>) -> bool {
    let how = How {
        tags: true,
        around: None,
    };
    alike(cx, x, y, how)
}

fn alike(cx: &mut Compare<'_>, x: Option<In>, y: Option<In>, how: How<'_>) -> bool {
    match (x, y) {
        (Some(x), Some(y)) => x == y || both(cx, x, y, how),
        (None, None) => true,
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// Whether two types of one of the kinds that are made of element
/// types alone agree: basic types, arrays, slices, pointers, maps and
/// channels, whose directions count where `directed`. `inner` says
/// whether two element types agree. `false` for the other kinds and
/// for two kinds.
#[inline]
pub fn of_elements<F>(x: Type, y: Type, directed: bool, mut inner: F) -> bool
where
    F: FnMut(TypeId, TypeId) -> bool,
{
    match (x, y) {
        (Type::Basic(a), Type::Basic(b)) => a.kind() == b.kind(),
        (Type::Array(a), Type::Array(b)) => {
            let (first, second) = (a.len.get(), b.len.get());
            (first < 0 || second < 0 || first == second) && inner(a.elem, b.elem)
        }
        (Type::Slice(a), Type::Slice(b)) | (Type::Pointer(a), Type::Pointer(b)) => inner(a, b),
        (Type::Map(a), Type::Map(b)) => inner(a.key, b.key) && inner(a.elem, b.elem),
        (Type::Chan(a), Type::Chan(b)) => (!directed || a.dir == b.dir) && inner(a.elem, b.elem),
        _ => false,
    }
}

/// Whether two types that are not nil are identical.
fn both(cx: &mut Compare<'_>, x: In, y: In, how: How<'_>) -> bool {
    if x == y {
        return true;
    }
    let ((x, first), (y, second)) = (cx.node(x), cx.node(y));
    if x == y {
        return true;
    }
    let types = &cx.store().types;
    match (first, second) {
        (Type::Struct(a), Type::Struct(b)) => same_structs(cx, (x.env, a), (y.env, b), how),
        (Type::Tuple(_), Type::Tuple(_)) => same_tuples(cx, Some(x), Some(y), how),
        (Type::Signature(a), Type::Signature(b)) => {
            let (a, b) = (types.signature(a), types.signature(b));
            same_signatures(cx, (x.env, a), (y.env, b), how)
        }
        (Type::Union(_), Type::Union(_)) => {
            let (first, second) = (union_set(cx, x), union_set(cx, y));
            equal(cx, &first.unwrap_or_default(), &second.unwrap_or_default())
        }
        (Type::Interface(a), Type::Interface(b)) => {
            same_interfaces(cx, (a, x.env), (b, y.env), how)
        }
        (Type::Named(a), Type::Named(b)) => match (types.named(a), types.named(b)) {
            (Some(a), Some(b)) if a.inst.is_none() && b.inst.is_none() => a.obj == b.obj,
            (Some(a), Some(b)) => a.obj == b.obj && same_instances(cx, (x, a), (y, b)),
            _ => false,
        },
        (Type::TypeParam(_), Type::TypeParam(_)) => cx.stands_for(x) == cx.stands_for(y),
        // Two aliases that a checker has not read to their ends: Go
        // takes each for nil, and nil is identical to nil.
        (Type::Alias(_), Type::Alias(_)) => true,
        _ => of_elements(first, second, true, |a, b| {
            both(cx, x.inner(a), y.inner(b), how)
        }),
    }
}

/// Whether two defined types were declared by one declaration, as Go's
/// `identicalOrigin`: they have one name, and where one was made from
/// an instance, which has a name of its own in Go, the other was made
/// from the same one.
pub fn same_origin(store: &Store, x: &Named, y: &Named) -> bool {
    let orig = |named: &Named| Some(store.instances.get(named.inst?)?.orig);
    x.obj == y.obj && origins_agree(store, orig(x), orig(y))
}

/// Whether what two defined types of one name were made from, if they
/// are instances, lets them be one declaration.
#[inline]
fn origins_agree(store: &Store, first: Option<TypeId>, second: Option<TypeId>) -> bool {
    let nested = |orig: Option<TypeId>| orig.and_then(|orig| instance_of(store, orig)).is_some();
    first == second || !(nested(first) || nested(second))
}

/// Whether two defined types of one name, of which one at least is an
/// instance, have identical type arguments and are made from the same
/// type.
///
/// Go compares the arguments with a comparison of its own, which
/// compares tags whatever the one around it does.
fn same_instances(cx: &mut Compare<'_>, x: (In, Named), y: (In, Named)) -> bool {
    let store = cx.store();
    let instance = |named: Named| store.instances.get(named.inst?);
    let (Some(first), Some(second)) = (instance(x.1), instance(y.1)) else {
        return false;
    };
    let pool = &store.types.pools().types;
    let (targs, others) = (first.targs.of(pool), second.targs.of(pool));
    targs.len() == others.len()
        && origins_agree(store, Some(first.orig), Some(second.orig))
        && targs
            .iter()
            .zip(others)
            .all(|(&a, &b)| same(cx, Some(x.0.inner(a)), Some(y.0.inner(b))))
}

/// Whether two objects, each read in an environment, have identical
/// types.
fn same_typed(cx: &mut Compare<'_>, x: (Env, ObjId), y: (Env, ObjId), how: How<'_>) -> bool {
    let objects = &cx.store().objects;
    let typ = |(env, obj): (Env, ObjId)| {
        let typ = objects.get(obj).and_then(|object| object.typ);
        typ.map(|typ| In { typ, env })
    };
    alike(cx, typ(x), typ(y), how)
}

/// Whether two structs have as many fields with the same names in the
/// same places, embedded or not alike, with the same tags where `tags`
/// asks, and `same_types` holds for each two fields. A field is asked
/// before the next one is looked at.
pub fn matching_fields<F>(
    store: &Store,
    x: Struct,
    y: Struct,
    tags: bool,
    mut same_types: F,
) -> bool
where
    F: FnMut(ObjId, ObjId) -> bool,
{
    let pools = store.types.pools();
    let (fields, others) = (x.fields.of(&pools.objs), y.fields.of(&pools.objs));
    let (first_tags, other_tags) = (x.tags().of(&pools.tags), y.tags().of(&pools.tags));
    let tag = |tags: &[Name], index: usize| tags.get(index).copied().unwrap_or(Name::EMPTY);
    let same_field = |index: usize, f: ObjId, g: ObjId| {
        let (Some(first), Some(second)) = (store.objects.get(f), store.objects.get(g)) else {
            return false;
        };
        let exported = store.names.is_exported(first.name);
        first.is_embedded() == second.is_embedded()
            && (!tags || tag(first_tags, index) == tag(other_tags, index))
            && first.name == second.name
            && (exported || same_pkg(store, first.pkg, second.pkg))
    };
    let mut pairs = fields.iter().zip(others).enumerate();
    fields.len() == others.len()
        && pairs.all(|(index, (&f, &g))| same_field(index, f, g) && same_types(f, g))
}

fn same_structs(cx: &mut Compare<'_>, x: (Env, Struct), y: (Env, Struct), how: How<'_>) -> bool {
    let store = cx.store();
    matching_fields(store, x.1, y.1, how.tags, |f, g| {
        same_typed(cx, (x.0, f), (y.0, g), how)
    })
}

/// Whether two tuples have identical types in the same places. No
/// tuple is the tuple of nothing.
fn same_tuples(cx: &mut Compare<'_>, x: Option<In>, y: Option<In>, how: How<'_>) -> bool {
    if x == y {
        return true;
    }
    let types = &cx.store().types;
    let read = |at: Option<In>| at.map_or((Env::NONE, None), |at| (at.env, Some(at.typ)));
    let ((first, x), (second, y)) = (read(x), read(y));
    let (vars, others) = (types.vars(x), types.vars(y));
    let mut pairs = vars.iter().zip(others);
    vars.len() == others.len() && pairs.all(|(&v, &w)| same_typed(cx, (first, v), (second, w), how))
}

/// Whether two function types are identical. Those with type
/// parameters are compared as if they had the same ones.
fn same_signatures(
    cx: &mut Compare<'_>,
    x: (Env, Signature),
    y: (Env, Signature),
    how: How<'_>,
) -> bool {
    let ((x, a), (y, b)) = (x, y);
    if a.tparams.len() != b.tparams.len() {
        return false;
    }
    let read = |typ: Option<TypeId>, env| typ.map(|typ| In { typ, env });
    let rest = |cx: &mut Compare<'_>, first, second| {
        a.variadic == b.variadic
            && same_tuples(cx, read(a.params, first), read(b.params, second), how)
            && same_tuples(cx, read(a.results, first), read(b.results, second), how)
    };
    if a.tparams.is_empty() {
        return rest(cx, x, y);
    }
    let (first, second) = cx.bind((x, a.tparams), (y, b.tparams));
    same_bounds(cx, (first, a), (second, b), how) && rest(cx, first, second)
}

/// Whether the type parameters of two function types have identical
/// constraints.
fn same_bounds(
    cx: &mut Compare<'_>,
    x: (Env, Signature),
    y: (Env, Signature),
    how: How<'_>,
) -> bool {
    let types = &cx.store().types;
    let pool = &types.pools().types;
    let bound = |typ: TypeId, env| {
        if let Type::TypeParam(param) = types.get(typ) {
            param.bound.map(|typ| In { typ, env })
        } else {
            None
        }
    };
    let mut pairs = x.1.tparams.of(pool).iter().zip(y.1.tparams.of(pool));
    pairs.all(|(&p, &q)| alike(cx, bound(p, x.0), bound(q, y.0), how))
}

/// Whether two interfaces have the same type set, with identical
/// methods.
fn same_interfaces(
    cx: &mut Compare<'_>,
    x: (IfaceRef, Env),
    y: (IfaceRef, Env),
    how: How<'_>,
) -> bool {
    let (first, second) = (cx.interface_set(x.0, x.1), cx.interface_set(y.0, y.1));
    if first.comparable != second.comparable
        || !equal(cx, &first.terms, &second.terms)
        || first.methods.len() != second.methods.len()
    {
        return false;
    }
    let pair = Pair {
        x,
        y,
        around: how.around,
    };
    if pair.met() {
        return true;
    }
    let inside = How {
        around: Some(&pair),
        ..how
    };
    let store = cx.store();
    first.methods.iter().zip(&second.methods).all(|(f, g)| {
        same_id(store, f.obj, g.obj) && same_typed(cx, (f.env, f.obj), (g.env, g.obj), inside)
    })
}

/// Whether two types are identical where the tags of struct fields are
/// not compared. None is Go's nil.
pub fn same_but_tags(cx: &mut Compare<'_>, x: Option<In>, y: Option<In>) -> bool {
    let how = How {
        tags: false,
        around: None,
    };
    alike(cx, x, y, how)
}

/// Whether two types are identical, as Go's `Identical`.
#[must_use]
pub fn identical(store: &Store, x: TypeId, y: TypeId) -> bool {
    at_once(store, x, y).unwrap_or_else(|| {
        same(
            &mut Compare::new(store),
            Some(In::plain(x)),
            Some(In::plain(y)),
        )
    })
}

/// Whether two types are identical where that needs no comparison: one
/// type twice, or two basic types. It is most of what a checker asks.
#[inline]
#[must_use]
pub fn at_once(store: &Store, x: TypeId, y: TypeId) -> Option<bool> {
    if x == y {
        return Some(true);
    }
    if let (Type::Basic(a), Type::Basic(b)) = (store.types.get(x), store.types.get(y)) {
        return Some(a.kind() == b.kind());
    }
    None
}

/// Whether two types are identical where the tags of struct fields are
/// not compared, as Go's `IdenticalIgnoreTags`.
#[must_use]
pub fn identical_ignore_tags(store: &Store, x: TypeId, y: TypeId) -> bool {
    at_once(store, x, y).unwrap_or_else(|| {
        let mut cx = Compare::new(store);
        same_but_tags(&mut cx, Some(In::plain(x)), Some(In::plain(y)))
    })
}
