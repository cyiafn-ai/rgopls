//! What a store keeps about instances of generic types: what each was
//! made from, the contexts that find an instance again, and which
//! instance a question needed that is not expanded yet.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::id::{CtxId, InstRef, List, TypeId};
use crate::names::BuildMix;

/// What a defined type was instantiated from: Go's `instance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instance {
    /// The generic type.
    pub orig: TypeId,
    /// The type arguments.
    pub targs: List<TypeId>,
    /// The context that the instances made while this one is expanded
    /// are found in. It has one from when it is expanded, or from the
    /// instance of its package that it was made for.
    pub ctxt: Option<CtxId>,
    /// Whether Go panics when it expands the instance.
    pub failed: bool,
}

/// An instance that a context knows: Go's `ctxtEntry`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The generic type.
    pub orig: TypeId,
    /// The type arguments.
    pub targs: List<TypeId>,
    /// The instance.
    pub instance: TypeId,
}

/// An entry and where the entry is that the same context got for the
/// same hash after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// The entry.
    pub entry: Entry,
    /// The place of the next one.
    pub next: Option<usize>,
}

/// What a question needed that an instance has not made yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// The underlying type of the instance.
    Under(TypeId),
    /// Every method of the instance.
    Methods(TypeId),
    /// The method of the instance at this index.
    Method(TypeId, u32),
    /// The interface that the constraint of this type parameter of a
    /// checker stands for.
    Bound(TypeId),
}

/// A context and the hash of an instance.
type Key = (CtxId, u64);

/// The bits of the number of an instance in what is wanted.
const HALF: u32 = 32;

/// The bit of what is wanted that says it is the constraint of a
/// type parameter.
const BOUND: u64 = 1 << 63;

/// How deep an expansion may be inside another. Go has no limit and
/// runs out of stack.
const DEEPEST: u32 = 100;

/// The instances of a store and its contexts.
#[derive(Debug, Default)]
pub struct Instances {
    list: Vec<Instance>,
    /// How many contexts were made.
    contexts: usize,
    /// The first entry of a context for a hash.
    first: HashMap<Key, usize, BuildMix>,
    entries: Vec<Link>,
    /// What a question needed, or 0: the number of the instance, and
    /// above its 32 bits 1 for all its methods or two more than the
    /// index of one, or the number of a type parameter and the top
    /// bit.
    wanted: AtomicU64,
    /// How many expansions are running inside each other.
    depth: u32,
    /// A question needed something and was not asked again with it.
    stray: bool,
}

impl Instances {
    /// What the instance `at` was made from.
    #[must_use]
    pub fn get(&self, at: InstRef) -> Option<Instance> {
        self.list.get(at.index()).copied()
    }

    /// What the instance `at` was made from, to change it.
    pub fn get_mut(&mut self, at: InstRef) -> Option<&mut Instance> {
        self.list.get_mut(at.index())
    }

    /// Adds an instance. `None` when the table is full.
    pub fn push(&mut self, instance: Instance) -> Option<InstRef> {
        let at = InstRef::at(self.list.len())?;
        self.list.push(instance);
        Some(at)
    }

    /// A new context, as Go's `NewContext`. `None` when there are four
    /// billion.
    pub fn new_context(&mut self) -> Option<CtxId> {
        let ctxt = CtxId::at(self.contexts)?;
        self.contexts += 1;
        Some(ctxt)
    }

    /// The place of the first instance that `ctxt` knows for `hash`.
    /// [`Self::link`] gives the ones after it, in the order they were
    /// added.
    #[must_use]
    pub(crate) fn first(&self, ctxt: CtxId, hash: u64) -> Option<usize> {
        self.first.get(&(ctxt, hash)).copied()
    }

    /// The entry at the place `at`.
    #[must_use]
    pub(crate) fn link(&self, at: usize) -> Option<Link> {
        self.entries.get(at).copied()
    }

    /// Lets `ctxt` know `entry` for `hash`, after the ones it knows.
    pub(crate) fn add(&mut self, ctxt: CtxId, hash: u64, entry: Entry) {
        let at = self.entries.len();
        let mut last = self.first(ctxt, hash);
        while let Some(next) = last.and_then(|last| self.link(last)?.next) {
            last = Some(next);
        }
        match last.and_then(|last| self.entries.get_mut(last)) {
            Some(last) => last.next = Some(at),
            None => drop(self.first.insert((ctxt, hash), at)),
        }
        self.entries.push(Link { entry, next: None });
    }

    /// Notes what a question needed. The last need of a question is the
    /// one that is kept.
    pub fn want(&self, need: Need) {
        let (typ, more) = match need {
            Need::Under(typ) => (typ, 0),
            Need::Methods(typ) => (typ, 1),
            Need::Method(typ, index) => (typ, u64::from(index) + 2),
            Need::Bound(param) => (param, BOUND >> HALF),
        };
        let wanted = more << HALF | u64::from(typ.number());
        self.wanted.store(wanted, Ordering::Relaxed);
    }

    /// What a question needed since the last [`Self::take_wanted`]. The
    /// answer of that question is not Go's.
    #[must_use]
    pub fn pending(&self) -> Option<Need> {
        let wanted = self.wanted.load(Ordering::Relaxed);
        let number = usize::try_from(wanted & u64::from(u32::MAX)).ok()?;
        let typ = TypeId::at(number.checked_sub(1)?)?;
        if wanted & BOUND != 0 {
            return Some(Need::Bound(typ));
        }
        Some(match wanted >> HALF {
            0 => Need::Under(typ),
            1 => Need::Methods(typ),
            more => Need::Method(typ, u32::try_from(more.checked_sub(2)?).ok()?),
        })
    }

    /// Starts a question that is asked until it needs nothing. What
    /// a question before it needed and never got is a stray: that
    /// question was asked plainly and its answer was not Go's.
    pub fn begin(&mut self) {
        self.stray |= *self.wanted.get_mut() != 0;
    }

    /// Whether a question needed something and was not asked again
    /// with it since the last call. A checker asks at the end of a
    /// package and gives no answer for one where that happened.
    pub fn take_stray(&mut self) -> bool {
        self.begin();
        *self.wanted.get_mut() = 0;
        std::mem::take(&mut self.stray)
    }

    /// What a question needed, once.
    pub fn take_wanted(&mut self) -> Option<Need> {
        let wanted = self.pending();
        *self.wanted.get_mut() = 0;
        wanted
    }

    /// Starts an expansion inside the ones that are running. `false`
    /// when they are too deep.
    pub const fn enter(&mut self) -> bool {
        self.depth += 1;
        self.depth <= DEEPEST
    }

    /// Ends an expansion.
    pub const fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}
