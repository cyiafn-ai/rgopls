//! Instances of generic types: Go's `Instantiate`, `Checker.instance`
//! and the lookup of a `Context`.

use crate::causes::unmet_cause;
use crate::compare::Compare;
use crate::expand::settled;
use crate::id::{CtxId, List, PkgId, TypeId, append};
use crate::identical::identical;
use crate::implements::{Rule, Unmet, check};
use crate::instance::{Entry, Instance};
use crate::late::settle_bound;
use crate::store::Store;
use crate::subst::Subst;
use crate::tparams::type_params;
use crate::typehash::instance_hash;
use crate::types::{Alias, Named, Signature, Type};
use crate::typestring::{Qualifier, type_string};
use crate::under::unalias;

/// A new context, as Go's `NewContext`. `None` when a store has four
/// billion.
pub fn new_context(store: &mut Store) -> Option<CtxId> {
    store.instances.new_context()
}

/// The instance of the generic type `orig` with `targs`, as Go's
/// `Instantiate` without validation. An instance that `ctxt` knows is
/// found again.
///
/// A defined type is not looked into until the instance is expanded,
/// so it may have any number of type parameters. `None` where Go
/// panics: `orig` is no defined type, alias or function type, there is
/// no type argument, or an alias or function type has not as many type
/// parameters.
pub fn instantiate(
    store: &mut Store,
    ctxt: Option<CtxId>,
    orig: TypeId,
    targs: &[TypeId],
) -> Option<TypeId> {
    if targs.is_empty() {
        return None;
    }
    let ctxt = ctxt.or_else(|| store.instances.new_context())?;
    instance(store, (orig, targs), None, ctxt)
}

/// Why [`instantiate_checked`] makes no instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The type has no type parameters.
    NotGeneric,
    /// There are `got` type arguments for `want` type parameters.
    Count {
        /// How many type arguments there are.
        got: usize,
        /// How many type parameters the type has.
        want: usize,
    },
    /// The type argument `index` does not satisfy its constraint.
    Argument {
        /// Which type argument.
        index: usize,
        /// The type argument.
        arg: TypeId,
        /// The constraint with the type arguments in place.
        bound: TypeId,
        /// Why it is not satisfied.
        unmet: Unmet,
    },
}

impl Refused {
    /// The text of Go's error for the generic type `orig`. `None`
    /// where Go panics for the text.
    #[must_use]
    pub fn text(&self, store: &Store, orig: TypeId) -> Option<String> {
        let orig = type_string(store, Some(orig), Qualifier::Path);
        Some(match *self {
            Self::NotGeneric => {
                format!("cannot instantiate non-generic {orig}: has no type parameters")
            }
            Self::Count { got, want } => format!(
                "cannot instantiate {orig}: got {got} type arguments but have {want} type parameters"
            ),
            Self::Argument {
                arg, bound, unmet, ..
            } => unmet_cause(store, (arg, bound), &unmet, true, Qualifier::Path)?,
        })
    }
}

/// Whether each type argument satisfies the constraint of its type
/// parameter, and the first that does not, as Go's `Checker.verify`.
///
/// `targs` are as many as `orig` has type parameters. A checker asks
/// with `early` when the Go version of its file is before go1.20,
/// where an interface does not satisfy `comparable` (see
/// [`Unmet::Later`]). `None` where Go panics.
///
/// # Errors
///
/// [`Refused::Argument`] for the first type argument that does not
/// satisfy its constraint.
pub fn verify(
    store: &mut Store,
    orig: TypeId,
    targs: &[TypeId],
    (ctxt, early): (CtxId, bool),
) -> Option<Result<(), Refused>> {
    let tparams = type_params(store, orig);
    let tparams = tparams.of(&store.types.pools().types).to_vec();
    for (index, (&tparam, &arg)) in tparams.iter().zip(targs).enumerate() {
        // A constraint that a checker has not made an interface yet
        // becomes one here, as by Go's `iface`.
        settle_bound(store, tparam);
        let Type::TypeParam(param) = store.types.get(tparam) else {
            return None;
        };
        // The constraint names the type parameters, which stand for
        // the type arguments here.
        let bound = substituted(store, (orig, param.bound?), targs, None, ctxt)?;
        let (unmet, broken) = settled(store, |store| {
            let mut cx = Compare::new(store);
            (
                check(&mut cx, arg, bound, Rule::constraint(early)),
                cx.broken(),
            )
        });
        if broken {
            return None;
        }
        if let Some(unmet) = unmet {
            let refused = Refused::Argument {
                index,
                arg,
                bound,
                unmet,
            };
            return Some(Err(refused));
        }
    }
    Some(Ok(()))
}

/// The instance of the generic type `orig` with `targs`, as Go's
/// `Instantiate` when it validates.
///
/// `orig` has type parameters, as many as there are type arguments,
/// and each type argument satisfies its constraint. `None` where Go
/// panics.
///
/// # Errors
///
/// What is not so, as [`Refused`].
pub fn instantiate_checked(
    store: &mut Store,
    ctxt: Option<CtxId>,
    orig: TypeId,
    targs: &[TypeId],
) -> Option<Result<TypeId, Refused>> {
    let generic = matches!(
        store.types.get(orig),
        Type::Named(_) | Type::Alias(_) | Type::Signature(_)
    );
    if targs.is_empty() || !generic {
        return None;
    }
    let ctxt = ctxt.or_else(|| store.instances.new_context())?;
    let (got, want) = (targs.len(), type_params(store, orig).len());
    if want == 0 {
        return Some(Err(Refused::NotGeneric));
    }
    if got != want {
        return Some(Err(Refused::Count { got, want }));
    }
    if let Err(refused) = verify(store, orig, targs, (ctxt, false))? {
        return Some(Err(refused));
    }
    instance(store, (orig, targs), None, ctxt).map(Ok)
}

/// A new instance and its type arguments as a list.
type Made = (TypeId, List<TypeId>);

/// A new instance of the alias `orig`, while `expanding` is expanded.
/// The substitution makes one without asking a context, as Go does.
pub fn alias_instance(
    store: &mut Store,
    generic: (TypeId, &[TypeId]),
    expanding: Option<TypeId>,
    ctxt: CtxId,
) -> Option<TypeId> {
    new_alias(store, generic, expanding, ctxt).map(|(made, _)| made)
}

/// What a defined type was instantiated from, if it was.
#[must_use]
pub fn instance_of(store: &Store, typ: TypeId) -> Option<Instance> {
    store.instances.get(store.types.defined(typ)?.inst?)
}

/// The hash of the instance of `orig` with `targs`, with the instances
/// that writing it needs made.
fn hash_of(store: &mut Store, orig: TypeId, targs: &[TypeId]) -> Option<u64> {
    settled(store, |store| {
        instance_hash(&mut Compare::new(store), orig, targs)
    })
}

/// Whether Go writes the hash of the instance of `orig` with `targs`
/// without a panic: the first thing its `instance` does, before it
/// counts the type arguments of an alias.
pub fn hashes(store: &mut Store, orig: TypeId, targs: &[TypeId]) -> bool {
    hash_of(store, orig, targs).is_some()
}

/// Go's `Checker.instance`: an instance of `orig` that the context of
/// `expanding` or `ctxt` knows, or a new one, which both then know.
pub fn instance(
    store: &mut Store,
    (orig, targs): (TypeId, &[TypeId]),
    expanding: Option<TypeId>,
    ctxt: CtxId,
) -> Option<TypeId> {
    let lineage = expanding.and_then(|expanding| instance_of(store, expanding)?.ctxt);
    let ctxts = [lineage, Some(ctxt)];
    let hash = hash_of(store, orig, targs)?;
    let mut known = ctxts.iter().flatten();
    let found = known.find_map(|&ctxt| lookup(store, ctxt, hash, (orig, targs)));
    let (made, list) = match found {
        Some(found) => (found.instance, found.targs),
        None => create(store, (orig, targs), expanding, ctxt)?,
    };
    let mut entry = Entry {
        orig,
        targs: list,
        instance: made,
    };
    for ctxt in ctxts.into_iter().rev().flatten() {
        entry.instance = update(store, ctxt, hash, entry);
    }
    Some(entry.instance)
}

/// A new instance of `orig`, by the kind of type it is.
fn create(
    store: &mut Store,
    (orig, targs): (TypeId, &[TypeId]),
    expanding: Option<TypeId>,
    ctxt: CtxId,
) -> Option<Made> {
    let node = store.types.get(orig);
    if matches!(node, Type::Named(_)) {
        return new_named(store, (orig, targs), expanding);
    }
    if matches!(node, Type::Alias(_)) {
        return new_alias(store, (orig, targs), expanding, ctxt);
    }
    new_signature(store, (orig, targs), ctxt)
}

/// The first entry that `ctxt` knows for `hash` and that `same` takes.
fn find<F: FnMut(&mut Store, Entry) -> bool>(
    store: &mut Store,
    ctxt: CtxId,
    hash: u64,
    mut same: F,
) -> Option<Entry> {
    let mut at = store.instances.first(ctxt, hash);
    while let Some(link) = at.and_then(|at| store.instances.link(at)) {
        if same(store, link.entry) {
            return Some(link.entry);
        }
        at = link.next;
    }
    None
}

/// The instance of `orig` and `targs` that `ctxt` knows, as Go's
/// `Context.lookup`.
fn lookup(
    store: &mut Store,
    ctxt: CtxId,
    hash: u64,
    (orig, targs): (TypeId, &[TypeId]),
) -> Option<Entry> {
    find(store, ctxt, hash, |store, entry| {
        settled(store, |store| {
            let others = entry.targs.of(&store.types.pools().types);
            let same = |(&x, &y)| identical(store, x, y);
            targs.len() == others.len()
                && targs.iter().zip(others).all(same)
                && identical(store, orig, entry.orig)
        })
    })
}

/// Lets `ctxt` know the instance of `new` unless it knows an identical
/// one, which is then the answer: Go's `Context.update`.
pub fn update(store: &mut Store, ctxt: CtxId, hash: u64, new: Entry) -> TypeId {
    let known = find(store, ctxt, hash, |store, entry| {
        settled(store, |store| {
            identical(store, new.instance, entry.instance)
        })
    });
    if let Some(known) = known {
        return known.instance;
    }
    store.instances.add(ctxt, hash, new);
    new.instance
}

/// The package of the name of a defined type.
fn package(store: &Store, named: Named) -> Option<PkgId> {
    store.objects.get(named.obj)?.pkg
}

/// Go's `newNamedInstance`. The instance shares the context of
/// `expanding` when both are declared in one package, which is where a
/// type can be inside itself.
fn new_named(
    store: &mut Store,
    (orig, targs): (TypeId, &[TypeId]),
    expanding: Option<TypeId>,
) -> Option<Made> {
    let generic = store.types.defined(orig)?;
    let around = expanding.filter(|&expanding| {
        let around = store.types.defined(expanding);
        around.is_some_and(|around| package(store, around) == package(store, generic))
    });
    let ctxt = around.and_then(|around| instance_of(store, around)?.ctxt);
    let list = append(&mut store.types.pools_mut().types, targs);
    let inst = store.instances.push(Instance {
        orig,
        targs: list,
        ctxt,
        failed: false,
        live: store.instances.checker().is_some(),
        pos: store.instances.pos(),
    })?;
    let made = store.types.push_named(Named {
        inst: Some(inst),
        ..Named::of(generic.obj, None)
    });
    store.instances.needs_cleanup(made);
    Some((made, list))
}

/// The type arguments in place of the type parameters of `orig` in
/// `typ`. `None` where Go panics: they are not as many, or something
/// has no type.
fn substituted(
    store: &mut Store,
    (orig, typ): (TypeId, TypeId),
    targs: &[TypeId],
    expanding: Option<TypeId>,
    ctxt: CtxId,
) -> Option<TypeId> {
    let tparams = type_params(store, orig);
    let tparams = tparams.of(&store.types.pools().types).to_vec();
    if tparams.len() != targs.len() {
        return None;
    }
    let mut subst = Subst::new(store, (&tparams, targs), expanding, ctxt);
    let new = subst.typ(typ);
    (!subst.broken()).then_some(new)
}

/// Go's `newAliasInstance`: the right-hand side is substituted at once.
fn new_alias(
    store: &mut Store,
    (orig, targs): (TypeId, &[TypeId]),
    expanding: Option<TypeId>,
    ctxt: CtxId,
) -> Option<Made> {
    let Type::Alias(at) = store.types.get(orig) else {
        return None;
    };
    let generic = store.types.alias(at)?;
    let rhs = substituted(store, (orig, generic.rhs?), targs, expanding, ctxt)?;
    let list = append(&mut store.types.pools_mut().types, targs);
    let actual = unalias(store, rhs);
    let made = store.types.push_alias(Alias {
        tparams: generic.tparams,
        orig: Some(orig),
        targs: list,
        ..Alias::of(generic.obj, rhs, actual)
    });
    Some((made, list))
}

/// The function type `orig` with its type parameters replaced: it has
/// none then. `None` where Go asserts: it has type parameters of a
/// receiver.
///
/// The substitution makes no instance of a function type, so none is
/// made while a defined type is expanded.
fn new_signature(
    store: &mut Store,
    (orig, targs): (TypeId, &[TypeId]),
    ctxt: CtxId,
) -> Option<Made> {
    let Type::Signature(at) = store.types.get(orig) else {
        return None;
    };
    let generic = store.types.signature(at);
    if !generic.rparams.is_empty() || generic.tparams.is_empty() {
        return None;
    }
    let new = substituted(store, (orig, orig), targs, None, ctxt)?;
    let Type::Signature(at) = store.types.get(new) else {
        return None;
    };
    let plain = Signature {
        tparams: List::EMPTY,
        ..store.types.signature(at)
    };
    let made = if new == orig {
        store.types.push_signature(plain)
    } else {
        *store.types.signature_mut(at)? = plain;
        new
    };
    Some((made, append(&mut store.types.pools_mut().types, targs)))
}
