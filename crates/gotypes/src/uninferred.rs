//! Why no type arguments were inferred, and what Go says of it.

use crate::causes::missing_cause;
use crate::declare::name;
use crate::id::TypeId;
use crate::missing::Missing;
use crate::store::Store;
use crate::types::Type;
use crate::typestring::{Qualifier, type_string};

/// What was known of the type parameters when an argument did not fit
/// its parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// No type parameter had a type.
    Nothing,
    /// Some had, and none of those is in the type of the parameter.
    Unchanged,
    /// The type of the parameter with what was known in place.
    Written(TypeId),
}

/// Why [`crate::infer()`] found no type arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uninferred {
    /// An argument is invalid. Go has reported that and says nothing
    /// more.
    Invalid,
    /// The type of an argument does not unify with the type of its
    /// parameter.
    Mismatch {
        /// Which argument.
        arg: usize,
        /// The type of the argument.
        typ: TypeId,
        /// The type of the parameter, with the type arguments that
        /// were given in place.
        param: TypeId,
        /// What had been inferred.
        known: Known,
    },
    /// The type that a type parameter stands for does not go with its
    /// constraint.
    Unsatisfied {
        /// The type parameter.
        tparam: TypeId,
        /// What it stands for.
        typ: TypeId,
        /// The method of the constraint that the type lacks. None
        /// where the type does not unify with the underlying type
        /// that the type set of the constraint shares.
        missing: Option<Missing>,
    },
    /// Two untyped arguments for one type parameter are of kinds that
    /// have no larger kind.
    Untyped {
        /// The later of the two arguments.
        arg: usize,
        /// Its type.
        typ: TypeId,
        /// The largest kind of the arguments before it.
        max: TypeId,
        /// The type parameter.
        tparam: TypeId,
    },
    /// Nothing says what a type parameter stands for, or what was
    /// found for it still has a type parameter inside.
    Unknown {
        /// The type parameter.
        tparam: TypeId,
    },
}

/// How an [`Uninferred`] is worded.
#[derive(Clone, Copy, Debug)]
pub struct Wording<'a> {
    /// How packages are written.
    pub qualifier: Qualifier,
    /// The type parameters that were to be inferred.
    pub tparams: &'a [TypeId],
    /// What only the caller can write: for a mismatch the expression
    /// of the argument, and for an unknown type parameter the position
    /// where it is declared.
    pub detail: &'a str,
    /// Whether a mismatch is worded for a call the other way round,
    /// where a generic function is assigned to a function type.
    pub reverse: bool,
}

/// The name of a type parameter.
fn tparam_name(store: &Store, tparam: TypeId) -> &str {
    if let Type::TypeParam(param) = store.types.get(tparam) {
        name(store, param.obj)
    } else {
        ""
    }
}

/// The names of type parameters as a list in a sentence, as Go's
/// `typeParamsString`.
fn listed(store: &Store, tparams: &[TypeId]) -> String {
    let names: Vec<&str> = tparams.iter().map(|&t| tparam_name(store, t)).collect();
    match names.as_slice() {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [first, second] => format!("{first} and {second}"),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

impl Uninferred {
    /// The text of Go's error. `None` for an invalid argument, of
    /// which Go says nothing, and where Go panics for the text.
    #[must_use]
    pub fn text(&self, store: &Store, wording: &Wording<'_>) -> Option<String> {
        let text = |typ| type_string(store, Some(typ), wording.qualifier);
        let said = wording.detail;
        Some(match *self {
            Self::Invalid => return None,
            Self::Mismatch {
                typ, param, known, ..
            } => {
                let (typ, param) = (text(typ), text(param));
                match known {
                    Known::Nothing => {
                        let all = listed(store, wording.tparams);
                        format!("type {typ} of {said} does not match {param} (cannot infer {all})")
                    }
                    Known::Unchanged => format!("type {typ} of {said} does not match {param}"),
                    Known::Written(written) if wording.reverse => format!(
                        "inferred type {} for {param} does not match type {typ} of {said}",
                        text(written)
                    ),
                    Known::Written(written) => format!(
                        "type {typ} of {said} does not match inferred type {} for {param}",
                        text(written)
                    ),
                }
            }
            Self::Unsatisfied {
                tparam,
                typ,
                missing,
            } => {
                let Type::TypeParam(param) = store.types.get(tparam) else {
                    return None;
                };
                let bound = type_string(store, param.bound, wording.qualifier);
                let mut out = format!(
                    "{} (type {}) does not satisfy {bound}",
                    text(tparam),
                    text(typ)
                );
                if let Some(missing) = missing {
                    out.push(' ');
                    out.push_str(&missing_cause(store, typ, &missing, wording.qualifier)?);
                }
                out
            }
            Self::Untyped {
                typ, max, tparam, ..
            } => format!(
                "mismatched types {} and {} (cannot infer {})",
                text(max),
                text(typ),
                text(tparam)
            ),
            Self::Unknown { tparam } => {
                let name = tparam_name(store, tparam);
                format!("cannot infer {name} (declared at {said})")
            }
        })
    }
}
