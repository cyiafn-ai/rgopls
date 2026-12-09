//! The inference of type arguments: Go's `Checker.infer`.
//!
//! Go infers in one function that unifies and substitutes in turn. A
//! unifier here reads a store that it cannot change, so the work is in
//! three parts: the type arguments that are given are put into the
//! types of the parameters, a unifier finds what it can
//! (`inferunify.rs`), and what it found is simplified by putting the
//! types into each other.

use std::borrow::Cow;

use crate::compare::Compare;
use crate::cycles::kill_cycles;
use crate::expand::settled;
use crate::id::{CtxId, List, TypeId};
use crate::inferunify::{Stopped, unified};
use crate::inside::is_leaf;
use crate::parameterized::{Met, parameterized};
use crate::store::Store;
use crate::subst::Subst;
use crate::types::Type;
use crate::uninferred::{Known, Uninferred};

/// The type arguments of a call, one for each type parameter, or why
/// there are none.
pub type Inferred = Result<Vec<TypeId>, Uninferred>;

/// How an argument is given, as far as inference tells the modes of
/// Go's `operand` apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentKind {
    /// An operand that is invalid. An error was reported for it.
    Invalid,
    /// A value that is no constant and no variable, which is what an
    /// untyped nil is.
    Value,
    /// Any other operand: a constant, a variable.
    Other,
}

/// An argument of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Argument {
    /// Its type, which may be the type of an untyped constant.
    pub typ: TypeId,
    /// How it is given.
    pub kind: ArgumentKind,
}

/// A call of a generic function, as far as inference looks at it.
#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    /// The type parameters to find types for, at least one.
    pub tparams: &'a [TypeId],
    /// The type arguments that are given, for the first type
    /// parameters. One that is none is to be inferred.
    pub targs: &'a [Option<TypeId>],
    /// The types of the parameters.
    pub params: &'a [TypeId],
    /// The arguments, as many as there are parameters.
    pub args: &'a [Argument],
    /// Whether an interface is unified with a type by its methods,
    /// which the checker does from Go 1.21.
    pub interfaces: bool,
}

/// Each type parameter and the type that goes in its place: the type
/// parameter itself where it has none, as in Go's `substMap`. Where
/// none has a type there are no pairs: the substitution keeps the
/// type parameters without them.
fn places(tparams: &[TypeId], types: &[Option<TypeId>]) -> Vec<(TypeId, TypeId)> {
    if types.iter().all(Option::is_none) {
        return Vec::new();
    }
    let typ = |at: usize| types.get(at).copied().flatten();
    // Of a type parameter that is listed twice the later one counts,
    // as in Go's map.
    let pairs = tparams.iter().enumerate().rev();
    pairs
        .map(|(at, &tparam)| (tparam, typ(at).unwrap_or(tparam)))
        .collect()
}

/// The parts of an inference that change the store.
struct Work<'a> {
    store: &'a mut Store,
    ctxt: CtxId,
    tparams: &'a [TypeId],
    met: Met,
}

impl Work<'_> {
    /// What puts `types` in place of the type parameters.
    fn subst(&mut self, types: &[Option<TypeId>]) -> Subst<'_> {
        let places = places(self.tparams, types);
        Subst::of(self.store, places, None, self.ctxt).for_call(self.tparams)
    }

    /// The types of the parameters with the type arguments in them:
    /// the list itself where that changes none. `None` where Go
    /// panics.
    fn written<'t>(
        &mut self,
        targs: &[Option<TypeId>],
        params: &'t [TypeId],
    ) -> Option<Cow<'t, [TypeId]>> {
        let mut subst = self.subst(targs);
        let mut written = Cow::Borrowed(params);
        for (at, &param) in params.iter().enumerate() {
            let new = subst.typ(param);
            if new != param
                && let Some(slot) = written.to_mut().get_mut(at)
            {
                *slot = new;
            }
        }
        (!subst.broken()).then_some(written)
    }

    /// Whether `typ` has one of the type parameters inside. `None`
    /// where Go panics.
    fn has_tparams(&mut self, typ: TypeId) -> Option<bool> {
        let Self { tparams, met, .. } = self;
        settled(self.store, |store| {
            let mut cx = Compare::new(store);
            let has = parameterized(&mut cx, met, tparams, typ);
            (!cx.broken()).then_some(has)
        })
    }

    /// A function type that a substitution made is no generic function
    /// any more: it loses its own type parameters.
    ///
    /// Go leaves them while a type parameter of the call is still
    /// inside. Such a type is written anew in a later round or is
    /// never an answer, and neither a substitution nor the search for
    /// type parameters reads them.
    fn ungeneric(&mut self, typ: TypeId) {
        let Type::Signature(at) = self.store.types.get(typ) else {
            return;
        };
        if let Some(signature) = self.store.types.signature_mut(at) {
            signature.tparams = List::EMPTY;
        }
    }

    /// One round of putting what was found into the types at `dirty`,
    /// which keeps the places that changed: they are looked at again.
    /// `None` where Go panics.
    fn round(&mut self, inferred: &mut [Option<TypeId>], dirty: &mut Vec<usize>) -> Option<()> {
        let mut subst = self.subst(inferred);
        dirty.retain(|&at| {
            let Some(slot) = inferred.get_mut(at) else {
                return false;
            };
            let new = slot.map(|old| subst.typ(old));
            let changed = new != *slot;
            *slot = new;
            changed
        });
        if subst.broken() {
            return None;
        }
        for &at in dirty.iter() {
            if let Some(&Some(new)) = inferred.get(at) {
                self.ungeneric(new);
            }
        }
        Some(())
    }

    /// Puts the types that were found into each other until nothing
    /// changes, after those that are inside themselves are dropped.
    /// The type arguments `targs` are not written anew. `None` where
    /// Go panics.
    ///
    /// Types that have nothing inside, which most are, are done: no
    /// walk finds anything in them.
    fn simplified(
        &mut self,
        targs: &[Option<TypeId>],
        mut inferred: Vec<Option<TypeId>>,
    ) -> Option<Vec<Option<TypeId>>> {
        let store = &*self.store;
        let open = |typ: &Option<TypeId>| typ.is_some_and(|typ| !is_leaf(store, typ));
        if !inferred.iter().any(open) {
            return Some(inferred);
        }
        if !kill_cycles(store, self.tparams, &mut inferred) {
            return None;
        }
        let given = |at: usize| targs.get(at).is_some_and(Option::is_some);
        let found = inferred.iter().enumerate();
        let mut dirty: Vec<usize> = found
            .filter(|&(at, typ)| open(typ) && !given(at))
            .map(|(at, _)| at)
            .collect();
        while !dirty.is_empty() {
            self.round(&mut inferred, &mut dirty)?;
        }
        Some(inferred)
    }

    /// What was known when an argument did not fit the parameter of
    /// the type `param`, where `types` is what each type parameter
    /// stood for.
    fn known(&mut self, types: &[Option<TypeId>], param: TypeId) -> Option<Known> {
        if types.iter().all(Option::is_none) {
            return Some(Known::Nothing);
        }
        let mut subst = self.subst(types);
        let written = subst.typ(param);
        if subst.broken() {
            return None;
        }
        Some(if written == param {
            Known::Unchanged
        } else {
            Known::Written(written)
        })
    }

    /// Why the unifier stopped, as the caller gets it.
    fn refusal(
        &mut self,
        stopped: Stopped,
        params: &[TypeId],
        call: &Call<'_>,
    ) -> Option<Uninferred> {
        Some(match stopped {
            Stopped::Mismatch { arg, known } => {
                let (param, typ) = (*params.get(arg)?, call.args.get(arg)?.typ);
                let known = self.known(&known, param)?;
                Uninferred::Mismatch {
                    arg,
                    typ,
                    param,
                    known,
                }
            }
            Stopped::Unsatisfied {
                tparam,
                typ,
                missing,
            } => Uninferred::Unsatisfied {
                tparam,
                typ,
                missing,
            },
            Stopped::Untyped { arg, max, tparam } => Uninferred::Untyped {
                arg,
                typ: call.args.get(arg)?.typ,
                max,
                tparam,
            },
        })
    }

    /// The type arguments, where each type parameter has a type
    /// without type parameters inside.
    fn complete(&mut self, inferred: &[Option<TypeId>]) -> Option<Inferred> {
        let mut targs = Vec::with_capacity(inferred.len());
        for (&tparam, &typ) in self.tparams.iter().zip(inferred) {
            match typ {
                Some(typ) if !self.has_tparams(typ)? => targs.push(typ),
                _ => return Some(Err(Uninferred::Unknown { tparam })),
            }
        }
        Some(Ok(targs))
    }
}

/// The type arguments of a call of a generic function, one for each
/// type parameter: those that are given, and for the others what the
/// arguments and the constraints say, as Go's `Checker.infer`.
///
/// `ctxt` finds the instances that are made on the way, as the
/// context of a checker does. `None` where Go panics: for no type
/// parameter, more type arguments than type parameters, and
/// arguments that are not as many as the parameters.
///
/// # Errors
///
/// Why there are none, as [`Uninferred`].
pub fn infer(store: &mut Store, ctxt: Option<CtxId>, call: &Call<'_>) -> Option<Inferred> {
    let Call {
        tparams,
        targs,
        params,
        args,
        ..
    } = *call;
    let count = tparams.len();
    if count == 0 || targs.len() > count || params.len() != args.len() {
        return None;
    }
    let all: Option<Vec<TypeId>> = targs.iter().copied().collect();
    if let Some(all) = all.filter(|all| all.len() == count) {
        return Some(Ok(all));
    }
    if args.iter().any(|arg| arg.kind == ArgumentKind::Invalid) {
        return Some(Err(Uninferred::Invalid));
    }
    let ctxt = ctxt.or_else(|| store.instances.new_context())?;
    let mut work = Work {
        store,
        ctxt,
        tparams,
        met: Met::default(),
    };
    // A parameter is not unified with a type argument that is given:
    // that would ask for the same type where an assignment is enough.
    let params = work.written(targs, params)?;
    let found = settled(work.store, |store| unified(store, call, &params))?;
    let inferred = match found {
        Ok(inferred) => work.simplified(targs, inferred)?,
        Err(stopped) => return work.refusal(stopped, &params, call).map(Err),
    };
    work.complete(&inferred)
}
