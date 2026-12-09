//! The terms of a type set and the lists of them: Go's `typeterm.go` and
//! `termlist.go`.

use crate::compare::{Compare, In};
use crate::identical::same;
use crate::store::Store;
use crate::types::Term;

/// A term of a type set: a type, or with a tilde every type whose
/// underlying type it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typed {
    /// Whether the term is `~T`.
    pub tilde: bool,
    /// The type `T`.
    pub at: In,
}

/// The types of a type set: all of them, or those of a list of terms.
///
/// Go's list can also hold a term for no type and one for every type.
/// A list here has neither: the first is left out and the second makes
/// the whole list [`Terms::All`], which is what Go's `norm` does too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Terms {
    /// Every type.
    All,
    /// The types of these terms. No term is no type.
    Of(Vec<Typed>),
}

impl Default for Terms {
    fn default() -> Self {
        Self::NONE
    }
}

impl Terms {
    /// No type.
    pub const NONE: Self = Self::Of(Vec::new());

    /// Whether this is no type.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        matches!(self, Self::Of(terms) if terms.is_empty())
    }

    /// Whether this is every type.
    #[must_use]
    pub const fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }

    /// The terms, and none for every type.
    #[must_use]
    pub fn terms(&self) -> &[Typed] {
        match self {
            Self::All => &[],
            Self::Of(terms) => terms,
        }
    }
}

/// Whether two terms share no type, as Go's `term.disjoint`.
fn disjoint(cx: &mut Compare<'_>, x: Typed, y: Typed) -> bool {
    let of = |term: Typed, other: Typed| {
        if other.tilde {
            cx.under(term.at)
        } else {
            Some(term.at)
        }
    };
    let (ux, uy) = (of(x, y), of(y, x));
    !same(cx, ux, uy)
}

/// The place among `terms` of the first term that shares a type with
/// `y`, as Go's `overlappingTerm`: a term of an interface type shares
/// none.
#[must_use]
pub fn overlapping_term(store: &Store, terms: &[Term], y: Term) -> Option<usize> {
    let mut cx = Compare::new(store);
    let typed = |term: Term| Typed {
        tilde: term.tilde,
        at: In::plain(term.typ),
    };
    terms.iter().position(|&x| {
        cx.interface(In::plain(x.typ)).is_none() && !disjoint(&mut cx, typed(x), typed(y))
    })
}

/// The term `term` with every later term that shares a type with it,
/// which is marked as used: of the two the one with a tilde stays.
fn joined(cx: &mut Compare<'_>, mut term: Typed, later: &[Typed], used: &mut [bool]) -> Typed {
    for (&other, used) in later.iter().zip(used) {
        if *used || disjoint(cx, term, other) {
            continue;
        }
        *used = true;
        term = if term.tilde || !other.tilde {
            term
        } else {
            other
        };
    }
    term
}

/// Joins the terms that share a type, as Go's `termlist.norm`.
fn norm(cx: &mut Compare<'_>, list: &[Typed]) -> Vec<Typed> {
    let mut used = vec![false; list.len()];
    let mut out = Vec::with_capacity(list.len());
    for (index, &term) in list.iter().enumerate() {
        let (before, after) = used.split_at_mut(index + 1);
        if before.last() == Some(&false) {
            let later = list.get(index + 1..).unwrap_or_default();
            out.push(joined(cx, term, later, after));
        }
    }
    out
}

/// The types of either list, as Go's `termlist.union`.
pub fn union(cx: &mut Compare<'_>, x: &Terms, y: &Terms) -> Terms {
    let (Terms::Of(x), Terms::Of(y)) = (x, y) else {
        return Terms::All;
    };
    let both = [x.as_slice(), y.as_slice()].concat();
    Terms::Of(norm(cx, &both))
}

/// The types of both terms, as Go's `term.intersect`. None is no type.
fn meet(cx: &mut Compare<'_>, x: Typed, y: Typed) -> Option<Typed> {
    let narrow = !x.tilde || y.tilde;
    (!disjoint(cx, x, y)).then_some(if narrow { x } else { y })
}

/// The types of both lists, as Go's `termlist.intersect`.
pub fn intersect(cx: &mut Compare<'_>, x: &Terms, y: &Terms) -> Terms {
    let both = match (x, y) {
        (Terms::All, Terms::All) => return Terms::All,
        (Terms::All, Terms::Of(terms)) | (Terms::Of(terms), Terms::All) => terms.clone(),
        (Terms::Of(x), Terms::Of(y)) => {
            let mut both = Vec::new();
            for &first in x {
                both.extend(y.iter().filter_map(|&second| meet(cx, first, second)));
            }
            both
        }
    };
    Terms::Of(norm(cx, &both))
}

/// Whether every type of `x` is one of `y`, as Go's `termlist.subsetOf`.
pub fn subset(cx: &mut Compare<'_>, x: &Terms, y: &Terms) -> bool {
    if y.is_empty() {
        return x.is_empty();
    }
    match (x, y) {
        (_, Terms::All) => true,
        (Terms::All, Terms::Of(_)) => false,
        (Terms::Of(x), Terms::Of(y)) => x.iter().all(|&term| {
            y.iter()
                .any(|&over| !disjoint(cx, term, over) && (!term.tilde || over.tilde))
        }),
    }
}

/// Whether two lists are the same types, as Go's `termlist.equal`.
pub fn equal(cx: &mut Compare<'_>, x: &Terms, y: &Terms) -> bool {
    subset(cx, x, y) && subset(cx, y, x)
}
