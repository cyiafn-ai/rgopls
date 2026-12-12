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
use std::sync::{Mutex, PoisonError};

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
    /// Whether `found` holds anything.
    any: AtomicBool,
    /// What was found and not taken yet, in the order Go finds it.
    found: Mutex<Vec<Found>>,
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

    /// Notes what a computation found, if a checker reads.
    pub fn find(&self, found: Found) {
        if self.is_on() {
            let list = self.found.lock();
            list.unwrap_or_else(PoisonError::into_inner).push(found);
            self.any.store(true, Ordering::Relaxed);
        }
    }

    /// Whether something was found and not taken.
    #[must_use]
    pub fn has_found(&self) -> bool {
        self.any.load(Ordering::Relaxed)
    }

    /// What was found since the last time, in the order Go finds it.
    #[must_use]
    pub fn take(&self) -> Vec<Found> {
        self.any.store(false, Ordering::Relaxed);
        take(&mut *self.found.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
