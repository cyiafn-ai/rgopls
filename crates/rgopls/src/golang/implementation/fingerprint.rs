//! The fingerprint of a type: gopls's `util/fingerprint`.
//!
//! gopls's index of method sets compares the methods of types of
//! packages that need not share types by their fingerprints. Equal
//! fingerprints mean identical types but where type parameters are in
//! them, and a fingerprint with a type parameter matches another where
//! the parameter can stand for a part of it.
//!
//! gopls writes a fingerprint as text and parses it back into a tree
//! where it has a type parameter. Here it is the tree from the start:
//! two trees are equal where the texts would be.

use gotypes::{Basic, ChanDir, Store, Type, TypeId, unalias};

use super::type_of_object;

/// A fingerprint, or a part of one: gopls's S-expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Print<'s> {
    /// A word: the name of a basic or predeclared type, a field name,
    /// `true` or `false`, or the head of a list.
    Word(&'s str),
    /// A quoted string: a package path or a tag.
    Quoted(&'s str),
    /// A number: the length of an array or the direction of a channel.
    Number(i64),
    /// `(typeparam N)`: the type parameter at place `N` of its list.
    Param(u32),
    /// A list.
    List(Vec<Self>),
}

/// A word for a flag.
const fn flag(on: bool) -> Print<'static> {
    Print::Word(if on { "true" } else { "false" })
}

/// What writes a fingerprint.
struct Encoder<'s> {
    store: &'s Store,
}

/// The fingerprint of `typ`, a signature of a function or a method:
/// gopls's `fingerprint.Encode`.
///
/// gopls compares two fingerprints without a type parameter or an
/// interface with methods, which it calls tricky, by their texts, and
/// others by [`matches()`]. [`matches()`] of two that are not tricky is
/// their equality, so it serves for all.
#[must_use]
pub fn encode(store: &Store, typ: TypeId) -> Print<'_> {
    Encoder { store }.print(typ)
}

impl<'s> Encoder<'s> {
    /// The fingerprint of `typ`.
    fn print(&mut self, typ: TypeId) -> Print<'s> {
        let store = self.store;
        let list = |head: &'s str, rest: Vec<Print<'s>>| {
            let mut all = Vec::with_capacity(rest.len() + 1);
            all.push(Print::Word(head));
            all.extend(rest);
            Print::List(all)
        };
        match store.types.get(unalias(store, typ)) {
            Type::Named(_) => self.named(typ),
            Type::Array(array) => {
                let elem = self.print(array.elem);
                list("array", vec![Print::Number(array.len.get()), elem])
            }
            Type::Slice(elem) => list("slice", vec![self.print(elem)]),
            Type::Pointer(elem) => list("ptr", vec![self.print(elem)]),
            Type::Map(map) => list("map", vec![self.print(map.key), self.print(map.elem)]),
            Type::Chan(chan) => {
                let dir = match chan.dir {
                    ChanDir::SendRecv => 0,
                    ChanDir::SendOnly => 1,
                    ChanDir::RecvOnly => 2,
                };
                list("chan", vec![Print::Number(dir), self.print(chan.elem)])
            }
            Type::Tuple(_) => list("tuple", self.tuple(Some(typ))),
            Type::Basic(basic) => basic_print(basic),
            Type::Signature(at) => {
                let signature = store.types.signature(at);
                let mut parts = vec![Print::List(self.tuple_of(signature.params))];
                if signature.variadic {
                    parts.push(Print::Word("v"));
                }
                parts.push(Print::List(self.tuple_of(signature.results)));
                list("func", parts)
            }
            Type::Struct(_) => list("struct", self.fields(typ)),
            Type::Interface(_) => self.interface(typ),
            Type::TypeParam(param) => Print::Param(param.index),
            Type::Union(_) | Type::Alias(_) => Print::Word("invalid type"),
        }
    }

    /// The tuple `typ`, which may be none, as a list with its head.
    fn tuple_of(&mut self, typ: Option<TypeId>) -> Vec<Print<'s>> {
        let mut all = vec![Print::Word("tuple")];
        all.extend(self.tuple(typ));
        all
    }

    /// The types of the variables of the tuple `typ`.
    fn tuple(&mut self, typ: Option<TypeId>) -> Vec<Print<'s>> {
        let store = self.store;
        let vars = store.types.vars(typ).iter();
        let types = vars.filter_map(|&var| type_of_object(store, var));
        types.map(|typ| self.print(typ)).collect()
    }

    /// A defined type: its name, with its package, and its type
    /// arguments for an instance.
    fn named(&mut self, typ: TypeId) -> Print<'s> {
        let store = self.store;
        let Type::Named(at) = store.types.get(unalias(store, typ)) else {
            return Print::Word("invalid type");
        };
        let Some(named) = store.types.named(at) else {
            return Print::Word("invalid type");
        };
        let Some(object) = store.objects.get(named.obj) else {
            return Print::Word("invalid type");
        };
        let name = Print::Word(store.names.get(object.name));
        let named_print = match object.pkg.and_then(|pkg| store.packages.get(pkg)) {
            Some(pkg) => Print::List(vec![
                Print::Word("qual"),
                Print::Quoted(store.names.get(pkg.path)),
                name,
            ]),
            None => name,
        };
        let Some(instance) = named.inst.and_then(|inst| store.instances.get(inst)) else {
            return named_print;
        };
        let targs = instance.targs.of(&store.types.pools().types);
        let mut all = vec![Print::Word("inst"), named_print];
        all.extend(targs.iter().map(|&targ| self.print(targ)));
        Print::List(all)
    }

    /// The fields of the struct `typ`: each its name, whether it is
    /// embedded, its tag and its type.
    fn fields(&mut self, typ: TypeId) -> Vec<Print<'s>> {
        let store = self.store;
        let Type::Struct(shape) = store.types.get(typ) else {
            return Vec::new();
        };
        let tags = shape.tags().of(&store.types.pools().tags);
        let fields = shape.fields.of(&store.types.pools().objs);
        let mut all = Vec::with_capacity(fields.len() * 4);
        for (at, &field) in fields.iter().enumerate() {
            let Some(object) = store.objects.get(field) else {
                continue;
            };
            let name = store.names.get(object.name);
            let unexported = !store.names.is_exported(object.name);
            let pkg = object.pkg.and_then(|pkg| store.packages.get(pkg));
            all.push(pkg.filter(|_| unexported).map_or(Print::Word(name), |pkg| {
                Print::List(vec![
                    Print::Word("qual"),
                    Print::Quoted(store.names.get(pkg.path)),
                    Print::Word(name),
                ])
            }));
            let embedded = matches!(object.kind, gotypes::ObjKind::Var { embedded: true, .. });
            all.push(flag(embedded));
            all.push(Print::Quoted(
                tags.get(at).map_or("", |&tag| store.names.get(tag)),
            ));
            all.push(
                object
                    .typ
                    .map_or(Print::Word("invalid type"), |typ| self.print(typ)),
            );
        }
        all
    }

    /// An interface: `any` without methods, and one list for every
    /// interface with methods.
    fn interface(&self, typ: TypeId) -> Print<'s> {
        let methods = gotypes::type_set(self.store, typ).map_or(0, |set| set.methods.len());
        if methods == 0 {
            return Print::Word("any");
        }
        Print::List(vec![Print::Word("interface")])
    }
}

/// The fingerprint of a basic type: `byte` for the kind of `uint8`
/// and `rune` for that of `int32`, as gopls writes them.
fn basic_print(basic: Basic) -> Print<'static> {
    let kind = basic.kind();
    if kind == Basic::Uint8 {
        Print::Word("byte")
    } else if kind == Basic::Int32 {
        Print::Word("rune")
    } else if kind == Basic::UnsafePointer {
        Print::List(vec![
            Print::Word("qual"),
            Print::Quoted("unsafe"),
            Print::Word("Pointer"),
        ])
    } else {
        Print::Word(basic.name())
    }
}

/// Where the type parameters of one side are bound: each to a slot
/// that two parameters can share.
struct Bindings<'a, 's> {
    /// The slot of each type parameter of the first fingerprint, by
    /// its place.
    x: Vec<usize>,
    /// The slot of each type parameter of the second.
    y: Vec<usize>,
    /// What each slot holds.
    slots: Vec<Option<&'a Print<'s>>>,
}

/// The highest place of a type parameter in `print`, plus one.
fn params(print: &Print<'_>) -> usize {
    match print {
        Print::Param(at) => usize::try_from(*at).map_or(0, |at| at + 1),
        Print::List(all) => all.iter().map(params).max().unwrap_or(0),
        Print::Word(_) | Print::Quoted(_) | Print::Number(_) => 0,
    }
}

/// Whether the fingerprints `x` and `y` match: gopls's
/// `fingerprint.Matches`.
///
/// They match where they are equal once each type parameter stands
/// for one part, the same each time. The constraints of the
/// parameters are ignored.
#[must_use]
pub fn matches(x: &Print<'_>, y: &Print<'_>) -> bool {
    let (nx, ny) = (params(x), params(y));
    let mut bindings = Bindings {
        x: (0..nx).collect(),
        y: (nx..nx + ny).collect(),
        slots: vec![None; nx + ny],
    };
    bindings.unify(x, y)
}

/// Which side a fingerprint is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    X,
    Y,
}

impl<'a, 's> Bindings<'a, 's> {
    /// The slot of the type parameter at `at` of `side`.
    fn slot(&self, side: Side, at: u32) -> Option<usize> {
        let slots = if side == Side::X { &self.x } else { &self.y };
        slots.get(usize::try_from(at).ok()?).copied()
    }

    /// The slot of `print` on `side` if it is a type parameter.
    fn param_slot(&self, side: Side, print: &Print<'_>) -> Option<usize> {
        match print {
            Print::Param(at) => self.slot(side, *at),
            Print::Word(_) | Print::Quoted(_) | Print::Number(_) | Print::List(_) => None,
        }
    }

    /// Whether the slot `slot` occurs in `print`, read with the
    /// parameters of `side`: gopls's check that a parameter is not
    /// bound to a type that holds it.
    fn occurs(&self, slot: usize, print: &Print<'_>, side: Side) -> bool {
        match print {
            Print::Param(at) => self.slot(side, *at) == Some(slot),
            Print::List(all) => all.iter().any(|part| self.occurs(slot, part, side)),
            Print::Word(_) | Print::Quoted(_) | Print::Number(_) => false,
        }
    }

    /// Binds the slot `slot` to `print` unless it occurs in it.
    fn bind(&mut self, slot: usize, print: &'a Print<'s>, side: Side) -> bool {
        if self.occurs(slot, print, side) {
            return false;
        }
        if let Some(held) = self.slots.get_mut(slot) {
            *held = Some(print);
        }
        true
    }

    /// gopls's `uni`, with the first fingerprint read with the
    /// parameters of the first side and the second with the second,
    /// also where a bound parameter stands for a part of the other.
    fn unify(&mut self, x: &'a Print<'s>, y: &'a Print<'s>) -> bool {
        let (bx, by) = (self.param_slot(Side::X, x), self.param_slot(Side::Y, y));
        if bx.is_none() && by.is_none() {
            return self.unify_parts(x, y);
        }
        let held = |slot: Option<usize>, slots: &[Option<&'a Print<'s>>]| {
            let slot = slot?;
            slots.get(slot).copied().flatten()
        };
        let (hx, hy) = (held(bx, &self.slots), held(by, &self.slots));
        if let (Print::Param(at), Some(_), Some(by), None, None) = (x, bx, by, hx, hy) {
            // Two parameters that are not bound share a binding: the
            // first takes the slot of the second.
            let index = usize::try_from(*at).unwrap_or(usize::MAX);
            if let Some(entry) = self.x.get_mut(index) {
                *entry = by;
            }
            return true;
        }
        let x = hx.unwrap_or(x);
        let y = hy.unwrap_or(y);
        match (bx.filter(|_| hx.is_none()), by.filter(|_| hy.is_none())) {
            (Some(slot), _) => self.bind(slot, y, Side::Y),
            (None, Some(slot)) => self.bind(slot, x, Side::X),
            (None, None) => self.unify(x, y),
        }
    }

    /// Whether two parts, neither a type parameter, match.
    fn unify_parts(&mut self, x: &'a Print<'s>, y: &'a Print<'s>) -> bool {
        match (x, y) {
            (Print::List(xs), Print::List(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.unify(x, y))
            }
            _ => x == y,
        }
    }
}
