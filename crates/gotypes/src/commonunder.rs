//! The underlying type that all types of a type set share: Go's
//! `commonUnder`, which the specification called the core type.

use crate::compare::{Compare, In};
use crate::id::TypeId;
use crate::identical::same;
use crate::predicates::specific;
use crate::store::Store;
use crate::terms::Typed;
use crate::types::{Chan, ChanDir, Type};
use crate::typestring::{Qualifier, type_string};

/// Why the types of a type set share no underlying type. The types
/// are the two that differ, as the terms have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoCommon {
    /// The type set has no specific types, or one of them has no
    /// underlying type.
    NoSpecific,
    /// Two channel types have different element types.
    Elements(TypeId, TypeId),
    /// One channel type can only send and one can only receive.
    Directions(TypeId, TypeId),
    /// The underlying types differ.
    Differ(TypeId, TypeId),
    /// This type is not what the question wants: the caller says why.
    Unfit(TypeId),
}

impl NoCommon {
    /// The text of Go's error.
    #[must_use]
    pub fn text(&self, store: &Store, qualifier: Qualifier) -> String {
        let pair = |x, y| [x, y].map(|typ| type_string(store, Some(typ), qualifier));
        match *self {
            Self::NoSpecific | Self::Unfit(_) => "no specific type".to_owned(),
            Self::Elements(x, y) => {
                let [x, y] = pair(x, y);
                format!("channels {x} and {y} have different element types")
            }
            Self::Directions(x, y) => {
                let [x, y] = pair(x, y);
                format!("channels {x} and {y} have conflicting directions")
            }
            Self::Differ(x, y) => {
                let [x, y] = pair(x, y);
                format!("{x} and {y} have different underlying types")
            }
        }
    }
}

/// A type of a type set and its underlying type.
#[derive(Clone, Copy)]
struct Pair {
    typ: TypeId,
    under: In,
}

/// The channel type that `under` is, if it is one.
fn chan(cx: &Compare<'_>, under: In) -> Option<Chan> {
    if let Type::Chan(chan) = cx.store().types.get(under.typ) {
        Some(chan)
    } else {
        None
    }
}

/// The pair that stands for `so_far` and `next`: of two channel types
/// with one element type the one that can do less, and of two other
/// types with one underlying type the first.
fn join(cx: &mut Compare<'_>, so_far: Pair, next: Pair) -> Result<Pair, NoCommon> {
    let types = (so_far.typ, next.typ);
    if let (Some(first), Some(second)) = (chan(cx, so_far.under), chan(cx, next.under)) {
        let first_elem = Some(so_far.under.inner(first.elem));
        let second_elem = Some(next.under.inner(second.elem));
        if !same(cx, first_elem, second_elem) {
            return Err(NoCommon::Elements(types.0, types.1));
        }
        return if first.dir == second.dir || second.dir == ChanDir::SendRecv {
            Ok(so_far)
        } else if first.dir == ChanDir::SendRecv {
            Ok(next)
        } else {
            Err(NoCommon::Directions(types.0, types.1))
        };
    }
    if same(cx, Some(so_far.under), Some(next.under)) {
        Ok(so_far)
    } else {
        Err(NoCommon::Differ(types.0, types.1))
    }
}

/// The type of a term and what is under it. Go takes the type itself
/// for a term with a tilde, which a type set only has for a type that
/// is its own underlying type.
fn pair_of(cx: &Compare<'_>, term: Typed) -> Option<Pair> {
    let under = cx.under(term.at)?;
    Some(Pair {
        typ: term.at.typ,
        under,
    })
}

/// Go's `commonUnder` without a condition, for a question that is
/// being asked.
pub fn common(cx: &mut Compare<'_>, typ: TypeId) -> Result<TypeId, NoCommon> {
    common_if(cx, typ, |_| true)
}

/// Go's `commonUnder` with the condition `fits`, which is asked of
/// what is under each type of the type set before the type is
/// compared with those before it.
fn common_if(
    cx: &mut Compare<'_>,
    typ: TypeId,
    fits: fn(Type) -> bool,
) -> Result<TypeId, NoCommon> {
    let at = In::plain(typ);
    let Some(set) = specific(cx, at) else {
        let under = cx.under(at).ok_or(NoCommon::NoSpecific)?;
        return if fits(cx.store().types.get(under.typ)) {
            Ok(under.typ)
        } else {
            Err(NoCommon::Unfit(typ))
        };
    };
    let mut shared: Option<Pair> = None;
    for &term in set.terms.terms() {
        let next = pair_of(cx, term).ok_or(NoCommon::NoSpecific)?;
        if !fits(cx.store().types.get(next.under.typ)) {
            return Err(NoCommon::Unfit(next.typ));
        }
        shared = Some(match shared {
            Some(so_far) => join(cx, so_far, next)?,
            None => next,
        });
    }
    shared.map_or(Err(NoCommon::NoSpecific), |shared| Ok(shared.under.typ))
}

/// The underlying type that all types of the type set of `typ` share.
///
/// As Go's `commonUnder` without a condition: of a type that is no
/// type parameter its underlying type, and of channel types with one
/// element type the one that can do least.
///
/// # Errors
///
/// The types share none, or the type set has no specific types.
pub fn common_under(store: &Store, typ: TypeId) -> Result<TypeId, NoCommon> {
    common(&mut Compare::new(store), typ)
}

/// The underlying type that all types of the type set of `typ` share
/// when each of them fits: Go's `commonUnder` with a condition.
/// `fits` is asked of what is under a type.
///
/// # Errors
///
/// A type does not fit ([`NoCommon::Unfit`]), the types share no
/// underlying type, or the type set has no specific types.
pub fn common_under_if(
    store: &Store,
    typ: TypeId,
    fits: fn(Type) -> bool,
) -> Result<TypeId, NoCommon> {
    common_if(&mut Compare::new(store), typ, fits)
}
