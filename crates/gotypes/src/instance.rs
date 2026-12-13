//! What a store keeps about instances of generic types: what each was
//! made from, the contexts that find an instance again, and which
//! instance a question needed that is not expanded yet.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use gosyntax::ast::Pos;

use crate::id::{CtxId, InstRef, List, ObjId, TypeId};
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
    /// Whether the checker that made the instance is still at work
    /// and has not cleaned the instance up: Go's `check` of a defined
    /// type. The instance is then expanded as that checker does it.
    pub live: bool,
    /// Where the instance was asked for: the place of the type name
    /// that Go makes for each instance. An instance that is made
    /// while another is expanded has the place of that one.
    pub pos: Pos,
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
const DEEPEST: usize = 100;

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
    /// The instances whose expansions are running inside each other.
    running: Vec<InstRef>,
    /// A question needed something and was not asked again with it.
    stray: bool,
    /// The checker that is at work.
    work: Checking,
    /// Whether an expansion was stopped because it was too deep.
    deep: bool,
    /// The method of a generic type that an instance waits for: a
    /// checker has not read its declaration yet.
    awaited: Option<ObjId>,
}

/// What a store knows of the checker that is at work on it.
#[derive(Debug, Default)]
pub struct Checking {
    /// The context of the checker, if one is at work: Go's
    /// `Checker.context`.
    checker: Option<CtxId>,
    /// Whether what is made now is made without the checker, while
    /// an instance that it has cleaned up is expanded.
    apart: bool,
    /// Where the instances that are made now are asked for.
    at: Pos,
    /// What was made for the checker and needs its cleanup, in the
    /// order it was made: Go's `cleaners`.
    cleaners: Vec<TypeId>,
    /// The new type parameters of the methods of instances, each
    /// with the one of the generic method that it stands for, until
    /// the checker takes them: Go's `recordCanon` in `subst`.
    canons: Vec<(TypeId, TypeId)>,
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

    /// Notes what a question needed. The first need of a question is
    /// the one that is kept: Go makes it there, before what the
    /// question needs after it.
    pub fn want(&self, need: Need) {
        let (typ, more) = match need {
            Need::Under(typ) => (typ, 0),
            Need::Methods(typ) => (typ, 1),
            Need::Method(typ, index) => (typ, u64::from(index) + 2),
            Need::Bound(param) => (param, BOUND >> HALF),
        };
        let wanted = more << HALF | u64::from(typ.number());
        if self.wanted.load(Ordering::Relaxed) == 0 {
            self.wanted.store(wanted, Ordering::Relaxed);
        }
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
    #[inline]
    pub fn begin(&mut self) -> bool {
        let stale = self.wants();
        if stale {
            self.stray = true;
        }
        stale
    }

    /// Whether the last question needed something.
    #[inline]
    #[must_use]
    pub fn wants(&mut self) -> bool {
        *self.wanted.get_mut() != 0
    }

    /// Whether a question needed something and was not asked again
    /// with it since the last call. A checker asks at the end of a
    /// package and gives no answer for one where that happened.
    pub fn take_stray(&mut self) -> bool {
        self.begin();
        *self.wanted.get_mut() = 0;
        self.stray |= self.awaited.take().is_some();
        std::mem::take(&mut self.stray)
    }

    /// Notes that an instance cannot make a method before a checker
    /// has read the declaration of `method`, the one of its generic
    /// type. Go's checker reads it right there; here the question
    /// ends with an answer that is not Go's, and the checker reads
    /// the declaration and asks again.
    pub const fn wait_for(&mut self, method: ObjId) {
        self.awaited = Some(method);
    }

    /// The method that the last question waits for, once. A checker
    /// that never takes it gets a stray at the end ([`Self::take_stray`]).
    pub const fn take_awaited(&mut self) -> Option<ObjId> {
        self.awaited.take()
    }

    /// Whether a question waits for the declaration of a method.
    #[must_use]
    pub const fn waits(&self) -> bool {
        self.awaited.is_some()
    }

    /// What a question needed, once.
    pub fn take_wanted(&mut self) -> Option<Need> {
        let wanted = self.pending();
        *self.wanted.get_mut() = 0;
        wanted
    }

    /// Starts the expansion of `inst` inside the ones that are
    /// running. `false` when they are too deep, which is noted.
    pub fn enter(&mut self, inst: InstRef) -> bool {
        self.running.push(inst);
        self.deep |= self.running.len() > DEEPEST;
        self.running.len() <= DEEPEST
    }

    /// Whether each expansion that is running was started for an
    /// instance that was made after the one around it: every one made
    /// the next. Expansions that are too deep and do so go on without
    /// end in Go, each with larger type arguments; ones that go into
    /// the type arguments, which were made before, come to an end.
    #[must_use]
    pub fn each_made_the_next(&self) -> bool {
        self.running
            .is_sorted_by(|outer, inner| outer.index() < inner.index())
    }

    /// Whether the expansion of `inst` is running.
    #[must_use]
    pub fn runs(&self, inst: InstRef) -> bool {
        self.running.contains(&inst)
    }

    /// Whether an expansion was stopped because it was too deep since
    /// the last call. Go's stack overflows there.
    pub const fn take_deep(&mut self) -> bool {
        std::mem::replace(&mut self.deep, false)
    }

    /// Notes that a checker is at work from now on, with a new
    /// context of its own. What is made until it is done is made for
    /// it, as Go's types have a `check`. The answer is what was known
    /// of the checker around it, an importer's caller, which
    /// [`Self::checked`] takes back.
    pub fn check(&mut self) -> Checking {
        let work = Checking {
            checker: self.new_context(),
            ..Checking::default()
        };
        std::mem::replace(&mut self.work, work)
    }

    /// Notes that the checker at work is done, and that the one
    /// around it, `outer`, goes on.
    pub fn checked(&mut self, outer: Checking) {
        self.work = outer;
    }

    /// Whether a checker is at work.
    #[must_use]
    pub const fn checking(&self) -> bool {
        self.work.checker.is_some()
    }

    /// The context of the checker that what is made now is made for.
    #[must_use]
    pub fn checker(&self) -> Option<CtxId> {
        self.work.checker.filter(|_| !self.work.apart)
    }

    /// Makes what is made from now on for the checker that is at
    /// work if `live`, and without it if not. The answer is what to
    /// hand to [`Self::resume`] afterwards.
    pub const fn work(&mut self, live: bool) -> bool {
        std::mem::replace(&mut self.work.apart, !live)
    }

    /// Goes back to what [`Self::work`] changed.
    pub const fn resume(&mut self, apart: bool) {
        self.work.apart = apart;
    }

    /// Says where the instances that are made from now on are asked
    /// for, and answers what was said before, to say again
    /// afterwards.
    pub const fn at(&mut self, pos: Pos) -> Pos {
        std::mem::replace(&mut self.work.at, pos)
    }

    /// Where the instances that are made now are asked for.
    #[must_use]
    pub const fn pos(&self) -> Pos {
        self.work.at
    }

    /// Notes that the new type parameter `fresh` of a method of an
    /// instance stands for `old`, the one of the generic method: Go's
    /// `recordCanon` in `subst`. Without a checker nothing is noted.
    pub fn note_canon(&mut self, fresh: TypeId, old: TypeId) {
        if self.checker().is_some() {
            self.work.canons.push((fresh, old));
        }
    }

    /// What [`Self::note_canon`] noted since this was asked last.
    pub fn take_canons(&mut self) -> Vec<(TypeId, TypeId)> {
        std::mem::take(&mut self.work.canons)
    }

    /// Notes that `typ` was made for the checker at work and needs
    /// its cleanup: Go's `needsCleanup`. Without a checker nothing is
    /// noted.
    pub fn needs_cleanup(&mut self, typ: TypeId) {
        if self.checker().is_some() {
            self.work.cleaners.push(typ);
        }
    }

    /// What needs the cleanup of the checker at the place `at`, in
    /// the order it was made. The list grows while it is cleaned up.
    #[must_use]
    pub fn cleaner(&self, at: usize) -> Option<TypeId> {
        self.work.cleaners.get(at).copied()
    }

    /// Ends the expansion that was started last.
    pub fn leave(&mut self) {
        self.running.pop();
    }
}
