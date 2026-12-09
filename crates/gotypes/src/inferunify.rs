//! The part of inference that a unifier does, on a store it reads:
//! the arguments against their parameters, the constraints, and the
//! untyped arguments. The first half of Go's `Checker.infer`.

use crate::basic::Basic;
use crate::commonunder::common;
use crate::compare::{Compare, In};
use crate::id::TypeId;
use crate::implements::lacking;
use crate::infer::{Argument, ArgumentKind, Call};
use crate::missing::Missing;
use crate::parameterized::{Met, parameterized};
use crate::predicates::{default_type, is_typed, max_type, specific};
use crate::store::Store;
use crate::types::Type;
use crate::unify::{Mode, Unifier};

/// Where the unifier stopped.
#[derive(Debug)]
pub enum Stopped {
    /// The argument `arg` does not unify with its parameter. `known`
    /// is what each type parameter stood for then.
    Mismatch {
        arg: usize,
        known: Vec<Option<TypeId>>,
    },
    /// The type `typ` of `tparam` does not go with its constraint.
    Unsatisfied {
        tparam: TypeId,
        typ: TypeId,
        missing: Option<Missing>,
    },
    /// The untyped argument `arg` does not go with `max`, the largest
    /// kind of those before it for the type parameter `tparam`.
    Untyped {
        arg: usize,
        max: TypeId,
        tparam: TypeId,
    },
}

/// What a unifier found: what each type parameter stands for, or
/// where it stopped.
pub type Found = Result<Vec<Option<TypeId>>, Stopped>;

/// The underlying type that the type set of a constraint shares, or
/// its one term: Go's `coreTerm`.
struct Core {
    typ: TypeId,
    /// Whether the type set is this one type: one term without a
    /// tilde.
    only: bool,
}

fn core_term(cx: &mut Compare<'_>, tparam: TypeId) -> Option<Core> {
    let set = specific(cx, In::plain(tparam))?;
    if let [only] = set.terms.terms() {
        return Some(Core {
            typ: only.at.typ,
            only: !only.tilde,
        });
    }
    let typ = common(cx, tparam).ok()?;
    Some(Core { typ, only: false })
}

/// Whether an argument is the untyped nil, as Go's `operand.isNil`.
fn is_nil(arg: Argument) -> bool {
    arg.kind == ArgumentKind::Value && arg.typ == Basic::UntypedNil.id()
}

/// One run of the unifier.
struct Run<'a, 's> {
    unifier: Unifier<'s>,
    tparams: &'a [TypeId],
    met: Met,
}

impl Run<'_, '_> {
    fn has_tparams(&mut self, typ: TypeId) -> bool {
        parameterized(&mut self.unifier.cx, &mut self.met, self.tparams, typ)
    }

    /// Unifies each typed argument with its parameter where one of
    /// them has type parameters inside, and returns the untyped
    /// arguments of parameters that are a type parameter.
    fn arguments(&mut self, params: &[TypeId], args: &[Argument]) -> Result<Vec<usize>, Stopped> {
        let store = self.unifier.cx.store();
        let mut untyped = Vec::new();
        for (index, (&param, &arg)) in params.iter().zip(args).enumerate() {
            if !self.has_tparams(param) && !self.has_tparams(arg.typ) {
                continue;
            }
            let typed = is_typed(store, arg.typ);
            if typed && !self.unifier.unify(Some(param), Some(arg.typ), Mode::Assign) {
                let known = self.unifier.known(self.tparams);
                return Err(Stopped::Mismatch { arg: index, known });
            }
            // A default type is a basic type, which only a type
            // parameter takes, and nil has none.
            let waits = matches!(store.types.get(param), Type::TypeParam(_)) && !is_nil(arg);
            if !typed && waits {
                untyped.push(index);
            }
        }
        Ok(untyped)
    }

    /// Holds what a type parameter stands for against its constraint:
    /// the underlying type that the type set shares, and the methods.
    /// A type parameter without a type gets the one type of its
    /// constraint.
    fn constraint(&mut self, tparam: TypeId) -> Result<(), Stopped> {
        let stands = self.unifier.at(tparam);
        let core = core_term(&mut self.unifier.cx, tparam);
        let unsatisfied = |typ, missing| Stopped::Unsatisfied {
            tparam,
            typ,
            missing,
        };
        match (core, stands) {
            (Some(core), Some(typ)) => {
                if !self.unifier.unify(Some(typ), Some(core.typ), Mode::Inexact) {
                    return Err(unsatisfied(typ, None));
                }
            }
            (Some(core), None) if core.only => {
                self.unifier.settle(tparam, core.typ);
            }
            (Some(_) | None, _) => {}
        }
        let Some(typ) = stands.filter(|&typ| !self.has_tparams(typ)) else {
            return Ok(());
        };
        // The types of the methods may say what other type parameters
        // stand for.
        lacking(&mut self.unifier, typ, tparam)
            .map_or(Ok(()), |missing| Err(unsatisfied(typ, Some(missing))))
    }

    /// The constraints, again while that finds a type for one more
    /// type parameter.
    fn constraints(&mut self) -> Result<(), Stopped> {
        loop {
            let unknown = self.unifier.unknowns();
            for &tparam in self.tparams {
                self.constraint(tparam)?;
            }
            if self.unifier.unknowns() == unknown {
                return Ok(());
            }
        }
    }

    /// Gives each type parameter that still has no type the default
    /// type of the largest kind of its untyped arguments.
    ///
    /// Go sets these in the order of a map. Where two type parameters
    /// that were unified with each other get different types that way,
    /// Go's answer is one or the other. Here they are set in the
    /// order of their first untyped arguments.
    fn untyped(
        &mut self,
        params: &[TypeId],
        args: &[Argument],
        untyped: &[usize],
    ) -> Result<(), Stopped> {
        let store = self.unifier.cx.store();
        let mut largest: Vec<(TypeId, TypeId)> = Vec::new();
        for &arg in untyped {
            let (Some(&tparam), Some(given)) = (params.get(arg), args.get(arg)) else {
                continue;
            };
            if self.unifier.at(tparam).is_some() {
                continue;
            }
            let Some(entry) = largest.iter_mut().find(|entry| entry.0 == tparam) else {
                largest.push((tparam, given.typ));
                continue;
            };
            let Some(max) = max_type(store, entry.1, given.typ) else {
                let max = entry.1;
                return Err(Stopped::Untyped { arg, max, tparam });
            };
            entry.1 = max;
        }
        for (tparam, max) in largest {
            let default = default_type(store, max);
            if !is_typed(store, default) {
                // Go asserts that the default type is typed, which
                // that of nil is not.
                self.unifier.cx.fail();
            }
            self.unifier.settle(tparam, default);
        }
        Ok(())
    }
}

/// What each type parameter of `call` stands for by its arguments and
/// constraints, where `params` are the types of its parameters with
/// its type arguments in place. `None` where Go panics.
///
/// It reads a store and does not change it: ask it inside
/// [`crate::settled`].
pub fn unified(store: &Store, call: &Call<'_>, params: &[TypeId]) -> Option<Found> {
    let mut run = Run {
        unifier: Unifier::new(store, call.tparams, call.targs, call.interfaces),
        tparams: call.tparams,
        met: Met::default(),
    };
    let found = run
        .arguments(params, call.args)
        .and_then(|untyped| {
            run.constraints()?;
            run.untyped(params, call.args, &untyped)
        })
        .map(|()| run.unifier.known(call.tparams));
    (!run.unifier.broken()).then_some(found)
}
