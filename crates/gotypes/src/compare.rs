//! A type read under a substitution, and the state of one comparison.
//!
//! Go compares two generic function types by substituting the type
//! parameters of one for those of the other, which makes new types. A
//! store is not changed by a comparison, so here a type is read
//! [`In`] an [`Env`] that says what its type parameters stand for.

use std::borrow::Cow;
use std::cell::Cell;

use crate::basic::Basic;
use crate::id::{IfaceRef, InstRef, List, TypeId};
use crate::instance::Need;
use crate::late;
use crate::store::Store;
use crate::tparams::type_params;
use crate::types::{Type, TypeParam};
use crate::typeset::{TOP, TypeSet, compute, too_deep};

/// What the type parameters of a type stand for: none, or a frame of a
/// comparison and the frames around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Env(u32);

impl Env {
    /// Every type parameter stands for itself.
    pub const NONE: Self = Self(0);
}

/// A type as it is read under a substitution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct In {
    /// The type as the store has it.
    pub typ: TypeId,
    /// What its type parameters stand for.
    pub env: Env,
}

impl In {
    const INVALID: Self = Self::plain(Basic::Invalid.id());

    /// A type as the store has it.
    #[must_use]
    pub const fn plain(typ: TypeId) -> Self {
        Self {
            typ,
            env: Env::NONE,
        }
    }

    /// A type inside this one: it is read as this one is.
    #[must_use]
    pub const fn inner(self, typ: TypeId) -> Self {
        Self { typ, env: self.env }
    }

    /// A type inside this one that may be none.
    #[must_use]
    pub fn part(self, typ: Option<TypeId>) -> Option<Self> {
        typ.map(|typ| self.inner(typ))
    }
}

/// The type parameters of one function type and what they stand for.
#[derive(Clone, Copy, Debug)]
struct Frame {
    from: List<TypeId>,
    /// The type parameters they stand for, or none: then they are new.
    to: Option<List<TypeId>>,
    /// Two frames of one number stand for the same new type parameters.
    binder: u32,
    outer: Env,
}

/// What a type parameter stands for.
#[derive(Clone, Copy, Debug)]
pub enum Seat {
    /// A type parameter of the store.
    Free(TypeId),
    /// A type parameter that Go makes for a function type inside a type
    /// it substitutes in: the place in its list, and the environment its
    /// constraint is read in.
    Fresh {
        /// Which list of new type parameters.
        binder: u32,
        /// The place in the list.
        index: u32,
        /// Where the constraint is read.
        within: Env,
    },
}

impl PartialEq for Seat {
    fn eq(&self, other: &Self) -> bool {
        // Where the constraint is read tells no two seats apart.
        let key = |seat: Self| match seat {
            Self::Free(typ) => (Some(typ), 0, 0),
            Self::Fresh { binder, index, .. } => (None, binder, index),
        };
        key(*self) == key(*other)
    }
}

/// The state of one question about types: a comparison, a type set, a
/// predicate.
#[derive(Debug)]
pub struct Compare<'s> {
    store: &'s Store,
    frames: Vec<Frame>,
    binders: u32,
    /// The interfaces whose type sets are being computed.
    computing: Vec<(IfaceRef, Env)>,
    /// Whether Go panics on the way to its answer.
    broken: Cell<bool>,
    /// Whether the type sets are computed with no checker, as Go's
    /// `TypeParam.iface` of a type parameter that has none.
    quiet: bool,
}

impl<'s> Compare<'s> {
    /// A new state for a question about types of `store`.
    #[must_use]
    pub const fn new(store: &'s Store) -> Self {
        Self {
            store,
            frames: Vec::new(),
            binders: 0,
            computing: Vec::new(),
            broken: Cell::new(false),
            quiet: false,
        }
    }

    /// The store of the types.
    #[must_use]
    pub const fn store(&self) -> &'s Store {
        self.store
    }

    /// Whether Go panics on the way to its answer.
    #[must_use]
    pub const fn broken(&self) -> bool {
        self.broken.get()
    }

    /// Notes that Go panics here.
    pub fn fail(&self) {
        self.broken.set(true);
    }

    fn frame(&self, env: Env) -> Option<Frame> {
        let index = usize::try_from(env.0.checked_sub(1)?).ok()?;
        self.frames.get(index).copied()
    }

    fn push(&mut self, frame: Frame) -> Env {
        self.frames.push(frame);
        Env(u32::try_from(self.frames.len()).unwrap_or(0))
    }

    /// Makes the type parameters `to` of a function type read in `y`
    /// stand for the type parameters `from` of one read in `x`, as Go
    /// does to compare the two, and returns where each is read then.
    ///
    /// A function type that is read under a substitution has new type
    /// parameters in Go, so both lists stand for the same new ones. An
    /// [`Env`] is good for as long as the comparison lasts.
    pub fn bind(&mut self, x: (Env, List<TypeId>), y: (Env, List<TypeId>)) -> (Env, Env) {
        self.binders += 1;
        let binder = self.binders;
        if x.0 == Env::NONE {
            let frame = Frame {
                from: y.1,
                to: Some(x.1),
                binder,
                outer: y.0,
            };
            return (x.0, self.push(frame));
        }
        let fresh = |(outer, from)| Frame {
            from,
            to: None,
            binder,
            outer,
        };
        (self.push(fresh(x)), self.push(fresh(y)))
    }

    /// What the type parameter `param` stands for where it is read.
    fn seat(&self, at: In, param: TypeParam) -> Seat {
        let pool = &self.store.types.pools().types;
        let place = usize::try_from(param.index).unwrap_or(usize::MAX);
        let mut env = at.env;
        while let Some(frame) = self.frame(env) {
            if frame.from.of(pool).get(place) != Some(&at.typ) {
                env = frame.outer;
                continue;
            }
            let fresh = Seat::Fresh {
                binder: frame.binder,
                index: param.index,
                within: env,
            };
            let to = frame.to.map(|to| to.of(pool).get(place).copied());
            return to.map_or(fresh, |to| Seat::Free(to.unwrap_or(at.typ)));
        }
        Seat::Free(at.typ)
    }

    /// What a type parameter stands for, and none for another type.
    #[must_use]
    pub fn stands_for(&self, at: In) -> Option<Seat> {
        if let Type::TypeParam(param) = self.store.types.get(at.typ) {
            Some(self.seat(at, param))
        } else {
            None
        }
    }

    /// The type that `at` names, as Go's `Unalias` gives it after its
    /// substitution.
    ///
    /// Go does not substitute in what an alias or a defined type
    /// declares, and makes one with type parameters of its own the
    /// invalid type.
    #[must_use]
    pub fn open(&self, at: In) -> In {
        let types = &self.store.types;
        let plain = (List::EMPTY, at.typ);
        let (tparams, typ) = match types.get(at.typ) {
            Type::Alias(at_alias) => {
                let Some(alias) = types.alias(at_alias) else {
                    return In::plain(at.typ);
                };
                let Some(actual) = alias.actual.or_else(|| late::actual(types, at_alias)) else {
                    // An alias that a checker has not read to its end.
                    return In::plain(at.typ);
                };
                if at.env != Env::NONE && !alias.targs.is_empty() {
                    // An instance under a substitution is what it
                    // stands for, read under it.
                    return self.open(at.inner(actual));
                }
                (alias.tparams, actual)
            }
            Type::Named(named) => {
                if at.env == Env::NONE {
                    // Nothing is put into a type that is read plainly.
                    return at;
                }
                let Some(named) = types.named(named) else {
                    return In::plain(at.typ);
                };
                if let Some(inst) = named.inst {
                    return self.instance(at, inst);
                }
                (named.tparams, at.typ)
            }
            Type::Basic(_) => plain,
            Type::TypeParam(param) => {
                return match self.seat(at, param) {
                    Seat::Free(typ) => In::plain(typ),
                    Seat::Fresh { .. } => at,
                };
            }
            Type::Array(_)
            | Type::Slice(_)
            | Type::Pointer(_)
            | Type::Map(_)
            | Type::Chan(_)
            | Type::Tuple(_)
            | Type::Struct(_)
            | Type::Union(_)
            | Type::Signature(_)
            | Type::Interface(_) => return at,
        };
        if tparams.is_empty() || at.env == Env::NONE {
            In::plain(typ)
        } else {
            In::INVALID
        }
    }

    /// An instance of a defined type as it is read under a
    /// substitution: its type arguments are read under it. Go leaves an
    /// instance of a type without type parameters alone, and one with
    /// another number of type arguments is the invalid type.
    fn instance(&self, at: In, inst: InstRef) -> In {
        let Some(instance) = self.store.instances.get(inst) else {
            return at;
        };
        match type_params(self.store, instance.orig).len() {
            0 => In::plain(at.typ),
            count if count == instance.targs.len() => at,
            _ => In::INVALID,
        }
    }

    /// The type that `at` names, as [`Self::open`] gives it, and what
    /// the store has for it. Only an alias and a type that is read
    /// under a substitution name another.
    #[must_use]
    pub fn node(&self, at: In) -> (In, Type) {
        let types = &self.store.types;
        let node = types.get(at.typ);
        if at.env == Env::NONE && !matches!(node, Type::Alias(_)) {
            return (at, node);
        }
        let at = self.open(at);
        (at, types.get(at.typ))
    }

    /// Whether `at` is a type parameter, as Go's `isTypeParam`.
    #[must_use]
    pub fn is_type_param(&self, at: In) -> bool {
        let node = self.store.types.get(self.open(at).typ);
        matches!(node, Type::TypeParam(_))
    }

    /// Whether `at` is not the invalid type, as Go's `isValid`.
    #[must_use]
    pub fn is_valid(&self, at: In) -> bool {
        self.open(at).typ != Basic::Invalid.id()
    }

    /// The interface a constraint stands for, as Go's `TypeParam.iface`
    /// finds it. None where Go would wrap the constraint first, which
    /// the constructors have done.
    #[must_use]
    pub fn constraint(&self, bound: In) -> Option<In> {
        let empty = In::plain(self.store.universe.empty_interface);
        if self.is_type_param(bound) {
            return Some(empty);
        }
        let under = self.under(bound)?;
        if matches!(self.store.types.get(under.typ), Type::Interface(_)) {
            Some(under)
        } else {
            (under.typ == Basic::Invalid.id()).then_some(empty)
        }
    }

    /// The underlying type, as Go's `Underlying`. None is Go's nil: a
    /// defined type that has none yet.
    #[must_use]
    pub fn under(&self, at: In) -> Option<In> {
        let at = self.open(at);
        let types = &self.store.types;
        let node = types.get(at.typ);
        if let Type::Named(declared) = node {
            let named = types.named(declared)?;
            return match (named.underlying, named.inst) {
                (Some(under), None) => Some(In::plain(under)),
                // An instance is read as it is itself.
                (Some(under), Some(_)) => Some(at.inner(under)),
                (None, None) => late::under(self.store, declared, at.typ).map(In::plain),
                (None, Some(inst)) => self.unexpanded(at.typ, inst),
            };
        }
        if matches!(node, Type::Alias(_)) {
            // An alias that a checker has not read to its end: Go has
            // nothing to ask and panics.
            types.stick();
            return None;
        }
        let Type::TypeParam(param) = node else {
            return Some(at);
        };
        let within = match self.seat(at, param) {
            Seat::Free(_) => Env::NONE,
            Seat::Fresh { within, .. } => within,
        };
        let Some(bound) = param.bound else {
            // Go asks the constraint for its underlying type.
            self.fail();
            return None;
        };
        let found = self.constraint(In {
            typ: bound,
            env: within,
        });
        if types.watch().is_on() {
            self.asked((at.typ, param.checked), found);
        }
        found
    }

    /// What a checker's question about the type under the type
    /// parameter `param` does besides answering, as Go's
    /// `TypeParam.iface`: a constraint that is no interface is noted
    /// as wanted, for [`crate::settled`] to put it into one, and the
    /// type set of one that is an interface is computed, so that what
    /// is wrong with it is found here.
    ///
    /// Go computes it with the checker of the type parameter, which a
    /// renamed one has not (`checked`).
    #[cold]
    fn asked(&self, (param, checked): (TypeId, bool), found: Option<In>) {
        let Some(found) = found else {
            self.store.instances.want(Need::Bound(param));
            return;
        };
        let types = &self.store.types;
        if found.env == Env::NONE
            && let Type::Interface(interface) = types.get(found.typ)
            && let Some(set) = types.type_set(interface)
            && set.get().is_none()
        {
            // The sets that are being computed stay known: the
            // constraint may be one of them.
            let mut inner = Compare::new(self.store);
            inner.computing.clone_from(&self.computing);
            let watch = types.watch();
            let noted = watch.note(checked && types.interface(interface).live);
            inner.quiet = !checked;
            inner.interface_set(interface, Env::NONE);
            watch.note(noted);
        }
    }

    /// An instance that has no underlying type yet is noted as wanted,
    /// and Go panics for one that cannot be expanded.
    #[cold]
    fn unexpanded(&self, typ: TypeId, inst: InstRef) -> Option<In> {
        let instances = &self.store.instances;
        if instances.get(inst).is_some_and(|instance| instance.failed) {
            self.fail();
        } else {
            instances.want(Need::Under(typ));
        }
        None
    }

    /// The interface under `at` and where it is read, if that is what
    /// the underlying type of `at` is.
    #[must_use]
    pub fn interface(&self, at: In) -> Option<(IfaceRef, Env)> {
        let under = self.under(at)?;
        if let Type::Interface(interface) = self.store.types.get(under.typ) {
            Some((interface, under.env))
        } else {
            None
        }
    }

    /// The type set of an interface read in `env`. The one of an
    /// interface as the store has it is computed once and kept.
    ///
    /// A set that is computed inside another is kept and held
    /// (`Watch::leave`): when the outermost needed an instance, the
    /// sets inside it are forgotten before it is run again
    /// (`Arena::forget_held`), so that it finds everything again.
    pub fn interface_set(&mut self, at: IfaceRef, env: Env) -> Cow<'s, TypeSet> {
        let store = self.store;
        let interface = store.types.interface(at);
        // An interface of nothing is the same wherever it is read, and
        // the type set of `comparable` is not computed from what it has.
        let env = if interface.methods.is_empty() && interface.embeddeds.is_empty() {
            Env::NONE
        } else {
            env
        };
        let kept = store.types.type_set(at).filter(|_| env == Env::NONE);
        let watch = store.types.watch();
        if let Some(set) = kept.and_then(|kept| kept.get()).map(Cow::Borrowed) {
            // Go panics for the set of an interface that embeds one
            // whose set it panicked for.
            if set.broken {
                self.fail();
            }
            return set;
        }
        if self.computing.contains(&(at, env)) || too_deep(self, self.computing.len()) {
            return Cow::Borrowed(&TOP);
        }
        self.computing.push((at, env));
        // The first interface of a question says whether a checker
        // hears what is found, as the `Checker` that Go's computation
        // hands on to the interfaces inside.
        let first = self.computing.len() == 1;
        let noted = first.then(|| watch.note(!self.quiet && interface.live && env == Env::NONE));
        let mark = watch.enter();
        let was = self.broken.replace(false);
        let mut set = compute(self, at, env);
        set.broken |= self.broken.get();
        self.broken.set(was || set.broken);
        self.computing.pop();
        if let Some(noted) = noted {
            watch.note(noted);
        }
        let needed = store.instances.pending().is_some();
        let whole = watch.leave(mark, kept.map(|_| at), needed);
        match kept.filter(|_| whole) {
            Some(kept) => Cow::Borrowed(kept.get_or_init(|| set)),
            None => Cow::Owned(set),
        }
    }
}
