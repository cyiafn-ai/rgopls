//! The hash of an instance, by which a context finds it again: Go's
//! `Context.instanceHash` and the hashing mode of its type writer.
//!
//! Go writes a text and looks it up. Two instances are one to a context
//! when their texts are the same and they are identical, so what counts
//! is which identical types get the same text: the text names what
//! identity ignores, as the name of an alias, `byte` beside `uint8`,
//! and the order of a union. This hashes what Go writes, piece by piece.

use std::hash::{Hash as _, Hasher as _};
use std::mem::discriminant;

use crate::compare::{Compare, Env, In};
use crate::id::{AliasRef, IfaceRef, List, ObjId, TypeId};
use crate::instantiate::instance_of;
use crate::names::Mix;
use crate::nesting::Nesting;
use crate::tparams::{Piece, type_param_pieces};
use crate::types::{Signature, Struct, Type};

/// Go's `typeWriter` with a context.
struct Hash<'c, 's> {
    cx: &'c mut Compare<'s>,
    mix: Mix,
    /// The types that are being hashed.
    inside: Nesting,
    /// The type parameters of the function type that is being hashed,
    /// which are written by their place.
    tparams: List<TypeId>,
    /// Whether Go panics.
    failed: bool,
}

/// The hash of the instance of `orig` with `targs`, as Go's
/// `instanceHash`. `None` where Go panics: a type is inside itself, or
/// something has no type.
pub fn instance_hash(cx: &mut Compare<'_>, orig: TypeId, targs: &[TypeId]) -> Option<u64> {
    let mut hash = Hash::new(cx);
    hash.mix.write_u32(orig.number());
    hash.typ(Some(orig));
    for &targ in targs {
        hash.typ(Some(targ));
    }
    (!hash.failed).then(|| hash.mix.finish())
}

impl<'c, 's> Hash<'c, 's> {
    fn new(cx: &'c mut Compare<'s>) -> Self {
        Self {
            cx,
            mix: Mix::default(),
            inside: Nesting::default(),
            tparams: List::EMPTY,
            failed: false,
        }
    }

    /// Which of its cases `case` is: the kind of a type, the direction
    /// of a channel.
    fn case<T>(&mut self, case: &T) {
        discriminant(case).hash(&mut self.mix);
    }

    /// Hashes `typ`, unless Go has panicked already: it stops at the
    /// first type that is inside itself, which a term, hashed afresh,
    /// would otherwise follow without end.
    fn typ(&mut self, typ: Option<TypeId>) {
        if self.failed {
            return;
        }
        let Some(typ) = typ.filter(|&typ| !self.inside.has(typ)) else {
            self.failed = true;
            return;
        };
        self.inside.push(typ);
        self.inner(typ);
        self.inside.pop();
    }

    fn inner(&mut self, typ: TypeId) {
        let store = self.cx.store();
        let pools = store.types.pools();
        let node = store.types.get(typ);
        self.case(&node);
        match node {
            Type::Basic(basic) => self.mix.write_u32(basic.id().number()),
            Type::Array(array) => {
                self.mix.write_i64(array.len.get());
                self.typ(Some(array.elem));
            }
            Type::Slice(elem) | Type::Pointer(elem) => self.typ(Some(elem)),
            Type::Map(map) => {
                self.typ(Some(map.key));
                self.typ(Some(map.elem));
            }
            Type::Chan(chan) => {
                self.case(&chan.dir);
                self.typ(Some(chan.elem));
            }
            Type::Struct(strukt) => self.strukt(strukt),
            Type::Tuple(vars) => self.tuple(vars.of(&pools.objs)),
            Type::Union(terms) => {
                for term in terms.of(&pools.terms) {
                    self.mix.write_u8(u8::from(term.tilde));
                    self.typ(Some(term.typ));
                }
            }
            Type::TypeParam(_) => {
                // One of the function type around it is written by its
                // place, and any other is itself.
                let bound = self.tparams.of(&pools.types);
                let place = bound.iter().position(|&param| param == typ);
                place.ok_or(typ).hash(&mut self.mix);
            }
            Type::Signature(at) => self.signature(store.types.signature(at)),
            Type::Interface(at) => self.interface(at),
            Type::Named(_) => self.named(typ),
            Type::Alias(at) => self.alias(typ, at),
        }
    }

    /// The fields of a struct: names, types and tags.
    fn strukt(&mut self, strukt: Struct) {
        let store = self.cx.store();
        let pools = store.types.pools();
        let fields = strukt.fields.of(&pools.objs);
        let tags = strukt.tags().of(&pools.tags);
        for (index, &field) in fields.iter().enumerate() {
            let object = store.objects.get(field);
            let name = object.filter(|object| !object.is_embedded());
            name.map(|object| object.name).hash(&mut self.mix);
            self.typ(object.and_then(|object| object.typ));
            tags.get(index).hash(&mut self.mix);
        }
    }

    /// A context tells defined types apart by what they are, and an
    /// instance has a number of its own. Go writes its type arguments
    /// too, and panics where it does for one.
    fn named(&mut self, typ: TypeId) {
        self.mix.write_u32(typ.number());
        let store = self.cx.store();
        let targs = instance_of(store, typ).map_or(List::EMPTY, |inst| inst.targs);
        for &targ in targs.of(&store.types.pools().types) {
            self.typ(Some(targ));
        }
    }

    /// The types of a parameter list. Their names do not count, and how
    /// many they are does: the results follow the parameters.
    fn tuple(&mut self, vars: &[ObjId]) {
        self.mix.write_usize(vars.len());
        let objects = &self.cx.store().objects;
        for &var in vars {
            self.typ(objects.get(var).and_then(|var| var.typ));
        }
    }

    fn signature(&mut self, signature: Signature) {
        let store = self.cx.store();
        let generic = !signature.tparams.is_empty();
        if generic {
            // Go asserts that no function type with type parameters is
            // inside another.
            self.failed |= !self.tparams.is_empty();
            self.tparams = signature.tparams;
            // Go writes a constraint once for neighbours that share it,
            // so `[P, Q any]` differs from two constraints that are
            // identical.
            type_param_pieces(store, signature.tparams, |piece| match piece {
                Piece::Param(param) => self.typ(Some(param)),
                Piece::Bound(bound) => self.typ(bound),
            });
        }
        self.mix.write_u8(u8::from(signature.variadic));
        self.tuple(store.types.vars(signature.params));
        self.tuple(store.types.vars(signature.results));
        if generic {
            self.tparams = List::EMPTY;
        }
    }

    /// An interface is hashed by its type set, so that the order of what
    /// it embeds does not count.
    fn interface(&mut self, at: IfaceRef) {
        let store = self.cx.store();
        let interface = store.types.interface(at);
        self.mix.write_u8(u8::from(interface.implicit));
        if interface.implicit
            && let ([], [only]) = (
                interface.methods.of(&store.types.pools().objs),
                interface.embeddeds.of(&store.types.pools().types),
            )
        {
            // Go writes `[P int]` as it is written.
            self.typ(Some(*only));
            return;
        }
        let set = self.cx.interface_set(at, Env::NONE);
        self.failed |= set.broken;
        for method in &set.methods {
            let object = store.objects.get(method.obj);
            let typ = object.and_then(|object| object.typ);
            if let (Some(object), Some(Type::Signature(at))) =
                (object, typ.map(|typ| store.types.get(typ)))
            {
                object.name.hash(&mut self.mix);
                self.signature(store.types.signature(at));
            }
        }
        // The terms are in no order, so their hashes are sorted. Go
        // starts a new writer for each, which forgets the type
        // parameters of a function type around the interface.
        if self.failed {
            return;
        }
        let terms = set.terms.terms().iter().map(|term| {
            let mut inner = Hash::new(self.cx);
            inner.typ(Some(term.at.typ));
            self.failed |= inner.failed;
            (term.tilde, inner.mix.finish())
        });
        let mut terms: Vec<(bool, u64)> = terms.collect();
        terms.sort_unstable();
        // The set of every type has no term, and so has the set of none.
        (set.terms.is_all(), terms).hash(&mut self.mix);
    }

    /// An alias is its name, its type arguments and the type it stands
    /// for.
    fn alias(&mut self, typ: TypeId, at: AliasRef) {
        let store = self.cx.store();
        let Some(alias) = store.types.alias(at) else {
            return;
        };
        let object = store.objects.get(alias.obj);
        // Two packages of one path are written the same.
        let pkg = object.and_then(|object| store.packages.get(object.pkg?));
        pkg.map(|pkg| pkg.path).hash(&mut self.mix);
        object.map(|object| object.name).hash(&mut self.mix);
        for &targ in alias.targs.of(&store.types.pools().types) {
            self.typ(Some(targ));
        }
        // Go writes what the type of the name stands for, which is the
        // alias unless the name had a type before.
        let declared = object.and_then(|object| object.typ).unwrap_or(typ);
        let named = if alias.orig.is_some() { typ } else { declared };
        self.typ(Some(self.cx.open(In::plain(named)).typ));
    }
}
