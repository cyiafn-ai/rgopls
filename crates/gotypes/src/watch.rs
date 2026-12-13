//! What a checker that reads the source of a package tells the types
//! and hears from them: the part of Go's `computeInterfaceTypeSet`
//! that needs a `Checker`.
//!
//! A type set is computed when it is first asked for, which can be in
//! the middle of any question about types. Go reports what is wrong
//! with the interface right there. Here the computation notes what it
//! found, and the checker reports it before it reports anything else.

use std::mem::take;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::id::{IfaceRef, ObjId, PkgId};

/// What the computation of a type set found that Go's checker reports.
/// An element is named by its place among the embedded types of the
/// interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The method `method` has the id of `other`, which the type set
    /// had before it. Each is declared by the interface itself or
    /// comes with an element of it.
    Twice {
        /// The interface whose type set was computed.
        interface: IfaceRef,
        /// The method that is left out.
        method: ObjId,
        /// The element that brought it.
        from: Option<u32>,
        /// The method of its id that the type set has.
        other: ObjId,
        /// The element that brought that one.
        other_from: Option<u32>,
    },
    /// An element that is no interface was left out, because the Go
    /// version of the source has none before go1.18.
    Early {
        /// The interface whose type set was computed.
        interface: IfaceRef,
        /// The element.
        element: u32,
    },
    /// An element that is a constraint interface of another package
    /// was left out, because the Go version of the source has none
    /// before go1.18.
    Constraint {
        /// The interface whose type set was computed.
        interface: IfaceRef,
        /// The element.
        element: u32,
    },
    /// A union whose type set has more than 100 terms was left out.
    Long {
        /// The interface whose type set was computed.
        interface: IfaceRef,
        /// The element.
        element: u32,
    },
}

/// Whether a checker reads source by these types, and what the
/// computations of type sets found for it.
#[derive(Debug, Default)]
pub struct Watch {
    /// [`Watch::OFF`], [`Watch::ON`] or [`Watch::EARLY`].
    mode: AtomicU8,
    /// The number of the package that the checker checks, or zero.
    pkg: AtomicU32,
    /// How much `found` holds.
    count: AtomicU32,
    /// What was found and not taken yet, in the order Go finds it.
    found: Mutex<Vec<Found>>,
    /// How many computations of type sets run inside each other.
    depth: AtomicU32,
    /// Whether the computation that runs is one of an interface of
    /// the checker, which is told what it finds.
    noting: AtomicBool,
    /// The interfaces whose type sets were computed and kept inside
    /// an outermost computation that has not ended whole. They stay
    /// when that one ends whole, and are forgotten when it needed an
    /// instance.
    held: Mutex<Vec<IfaceRef>>,
    /// Whether `held` holds anything.
    holding: AtomicBool,
}

/// What the outermost computation of a type set found before it
/// began: how much of the list there was.
#[derive(Clone, Copy, Debug)]
pub struct Mark(u32);

/// How many things `list` holds, as the watch counts them.
fn count_of(list: &[Found]) -> u32 {
    u32::try_from(list.len()).unwrap_or(u32::MAX)
}

/// The list behind a lock that a panic cannot have left half
/// written: every writer pushes or takes whole items.
fn open<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watch {
    /// No checker reads.
    const OFF: u8 = 0;
    /// A checker reads a file of go1.18 or later.
    const ON: u8 = 1;
    /// A checker reads a file of a Go version before go1.18.
    const EARLY: u8 = 2;

    /// Notes that a checker reads a file of the package `pkg` whose Go
    /// version has interface elements that are no interfaces if
    /// `elements` is true, or that no checker reads any more.
    pub fn read(&self, reader: Option<(PkgId, bool)>) {
        let mode = match reader {
            None => Self::OFF,
            Some((_, true)) => Self::ON,
            Some((_, false)) => Self::EARLY,
        };
        let pkg = reader.map_or(0, |(pkg, _)| pkg.number());
        self.pkg.store(pkg, Ordering::Relaxed);
        self.mode.store(mode, Ordering::Relaxed);
    }

    /// Whether the checker that reads checks the package `pkg`.
    #[must_use]
    pub fn reads(&self, pkg: PkgId) -> bool {
        self.pkg.load(Ordering::Relaxed) == pkg.number()
    }

    /// Whether a checker reads.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.mode.load(Ordering::Relaxed) != Self::OFF
    }

    /// Whether a checker reads a file whose Go version has no interface
    /// elements other than interfaces.
    #[must_use]
    pub fn is_early(&self) -> bool {
        self.mode.load(Ordering::Relaxed) == Self::EARLY
    }

    /// Notes what a computation found, if a checker reads and the
    /// interface is one of its own.
    pub fn find(&self, found: Found) {
        if self.notes() {
            self.change(|list| list.push(found));
        }
    }

    /// Changes the list of what was found, and counts it again.
    fn change(&self, change: impl FnOnce(&mut Vec<Found>)) {
        let count = {
            let mut list = open(&self.found);
            change(&mut list);
            count_of(&list)
        };
        self.count.store(count, Ordering::Relaxed);
    }

    /// Whether a checker reads and the type set that is computed is
    /// one of an interface that it made: Go's computation has a
    /// `Checker` then.
    #[must_use]
    pub fn notes(&self) -> bool {
        self.is_on() && self.noting.load(Ordering::Relaxed)
    }

    /// Says whether the computations from here on are of an interface
    /// that the checker made, and answers what was said before, to
    /// say again when they end.
    pub(crate) fn note(&self, live: bool) -> bool {
        let was = self.noting.load(Ordering::Relaxed);
        self.noting.store(live, Ordering::Relaxed);
        was
    }

    /// Starts a computation of a type set. For the outermost the
    /// answer is how much was found before it.
    pub(crate) fn enter(&self) -> Option<Mark> {
        let depth = self.depth.load(Ordering::Relaxed);
        self.depth.store(depth + 1, Ordering::Relaxed);
        (depth == 0).then(|| Mark(self.count.load(Ordering::Relaxed)))
    }

    /// Ends a computation of a type set, which is kept at `kept` if
    /// it is kept at all, and says whether what it computed is the
    /// set. `mark` is what [`Watch::enter`] answered and `needed`
    /// whether an instance is wanted that is not expanded.
    ///
    /// A set inside another computation is kept for now and held.
    /// When the outermost ends whole, the held sets stay. When it
    /// needed an instance, what it found is forgotten: all of it is
    /// computed again.
    pub(crate) fn leave(&self, mark: Option<Mark>, kept: Option<IfaceRef>, needed: bool) -> bool {
        let depth = self.depth.load(Ordering::Relaxed);
        self.depth.store(depth.saturating_sub(1), Ordering::Relaxed);
        let Some(mark) = mark else {
            if let Some(at) = kept {
                open(&self.held).push(at);
                self.holding.store(true, Ordering::Relaxed);
            }
            return true;
        };
        if needed {
            let before = usize::try_from(mark.0).unwrap_or(usize::MAX);
            self.change(|list| list.truncate(before));
        } else if self.holding.load(Ordering::Relaxed) {
            self.holding.store(false, Ordering::Relaxed);
            open(&self.held).clear();
        }
        !needed
    }

    /// The interfaces whose type sets were kept inside a computation
    /// that needed an instance that is not expanded: all of it is
    /// computed again, and they are forgotten.
    pub(crate) fn take_held(&self) -> Vec<IfaceRef> {
        if self.holding.load(Ordering::Relaxed) {
            self.holding.store(false, Ordering::Relaxed);
            take(&mut *open(&self.held))
        } else {
            Vec::new()
        }
    }

    /// Whether something was found and not taken.
    #[must_use]
    pub fn has_found(&self) -> bool {
        self.count.load(Ordering::Relaxed) != 0
    }

    /// What was found since the last time, in the order Go finds it.
    #[must_use]
    pub fn take(&self) -> Vec<Found> {
        self.count.store(0, Ordering::Relaxed);
        take(&mut *open(&self.found))
    }
}
