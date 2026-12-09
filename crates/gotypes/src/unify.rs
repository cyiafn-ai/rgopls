//! Unification: Go's `unify.go`. Two types are held against each other
//! to find what the type parameters in them stand for.

use crate::bindings::Bindings;
use crate::commonunder::common;
use crate::compare::{Compare, Env, In};
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::identical::{Pair, matching_fields, of_elements, same, same_origin};
use crate::inside::{typ_of, type_args};
use crate::missing::Judge;
use crate::store::Store;
use crate::types::{ChanDir, Named, Signature, Type};
use crate::typeset::Method;
use crate::under::as_defined;
use crate::unifyfaces::{exactly, has_methods, loosely};

/// How deep types may be inside each other. Go panics beyond.
const DEEPEST: u32 = 50;

/// How closely two types must agree to unify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A defined type unifies with its underlying type written out, a
    /// channel with one of another direction, and an interface with a
    /// type that has its methods.
    Inexact,
    /// As [`Mode::Inexact`] for the two types themselves, as an
    /// assignment allows, and exactly for the types inside them.
    Assign,
    /// The types are identical once the type parameters are replaced.
    Exact,
    /// What is inside two types of [`Mode::Assign`].
    AssignExact,
}

impl Mode {
    const fn exact(self) -> bool {
        matches!(self, Self::Exact | Self::AssignExact)
    }

    /// The mode for the types inside two types of this mode.
    const fn inside(self) -> Self {
        match self {
            Self::Assign | Self::AssignExact => Self::AssignExact,
            Self::Inexact | Self::Exact => self,
        }
    }
}

/// The type parameters to find types for and what is known of them so
/// far: Go's `unifier`.
///
/// It reads a store and does not change it. Where the store has
/// instances, make the unifier and ask it inside [`crate::settled`], so
/// that all of it is asked again once an instance is expanded.
#[derive(Debug)]
pub struct Unifier<'s> {
    pub(crate) cx: Compare<'s>,
    bindings: Bindings,
    depth: u32,
    /// Whether an interface is unified with a type by its methods.
    interfaces: bool,
}

/// A method that a type has is the one a constraint asks for when
/// their types unify exactly: what inference passes to Go's
/// `missingMethod`.
impl<'s> Judge<'s> for Unifier<'s> {
    fn cx(&mut self) -> &mut Compare<'s> {
        &mut self.cx
    }

    fn alike(&mut self, have: Method, method: Method) -> bool {
        let store = self.cx.store();
        let Some(found) = typ_of(store, have.obj) else {
            // Go's checker declares the method here and asserts that
            // it has a declaration.
            self.cx.fail();
            return false;
        };
        self.unify(Some(found), typ_of(store, method.obj), Mode::Exact)
    }
}

impl<'s> Unifier<'s> {
    /// A unifier for the type parameters `tparams`, of which the first
    /// have the types `targs` where those are not none, as Go's
    /// `newUnifier`. `interfaces` is Go's `enableInterfaceInference`,
    /// which the checker sets from Go 1.21.
    #[must_use]
    pub fn new(
        store: &'s Store,
        tparams: &[TypeId],
        targs: &[Option<TypeId>],
        interfaces: bool,
    ) -> Self {
        let cx = Compare::new(store);
        if targs.len() > tparams.len() {
            // Go asserts that there are no more types than type
            // parameters.
            cx.fail();
        }
        Self {
            cx,
            bindings: Bindings::new(tparams, targs),
            depth: 0,
            interfaces,
        }
    }

    /// Whether Go panics on the way to an answer so far.
    #[must_use]
    pub const fn broken(&self) -> bool {
        self.cx.broken()
    }

    /// The type that the type parameter `tparam` stands for so far, as
    /// Go's `unifier.at`.
    #[must_use]
    pub fn at(&self, tparam: TypeId) -> Option<TypeId> {
        self.bindings.stands(self.bindings.place(tparam)?)
    }

    /// Whether two type parameters were unified, so that a type for one
    /// is the type of the other.
    #[must_use]
    pub fn joined(&self, x: TypeId, y: TypeId) -> bool {
        self.bindings.joined(x, y)
    }

    /// How many type parameters have no type yet, as Go's
    /// `unifier.unknowns`.
    #[must_use]
    pub fn unknowns(&self) -> usize {
        self.bindings.unknowns()
    }

    /// What each of `tparams` stands for so far, as Go's
    /// `unifier.inferred`.
    pub(crate) fn known(&self, tparams: &[TypeId]) -> Vec<Option<TypeId>> {
        tparams.iter().map(|&tparam| self.at(tparam)).collect()
    }

    /// Gives the type parameter `tparam` the type `typ`, whatever it
    /// stands for, as Go's `unifier.set`.
    pub(crate) fn settle(&mut self, tparam: TypeId, typ: TypeId) {
        match self.bindings.place(tparam) {
            Some(place) => self.set(place, Some(typ)),
            // Go has no handle for it.
            None => self.cx.fail(),
        }
    }

    /// Whether `x` and `y` unify in `mode`, as Go's `unifier.unify`.
    /// What was found out on the way stays, also when they do not.
    pub fn unify(&mut self, x: Option<TypeId>, y: Option<TypeId>, mode: Mode) -> bool {
        self.nify(x, y, mode, None)
    }

    /// Go's `unifier.set`, which asserts that there is a type.
    fn set(&mut self, place: usize, typ: Option<TypeId>) {
        if !self.bindings.set(place, typ) {
            self.cx.fail();
        }
    }

    fn unalias(&self, typ: Option<TypeId>) -> Option<TypeId> {
        Some(self.cx.open(In::plain(typ?)).typ)
    }

    /// The place of `typ` if it is a type parameter of the unifier, as
    /// Go's `asBoundTypeParam`.
    fn bound(&self, typ: Option<TypeId>) -> Option<usize> {
        let typ = self.unalias(typ)?;
        let is_param = matches!(self.cx.store().types.get(typ), Type::TypeParam(_));
        self.bindings.place(typ).filter(|_| is_param)
    }

    fn defined(&self, typ: Option<TypeId>) -> Option<(TypeId, &'s Named)> {
        as_defined(self.cx.store(), typ?)
    }

    fn is_type_param(&self, typ: Option<TypeId>) -> bool {
        typ.is_some_and(|typ| self.cx.is_type_param(In::plain(typ)))
    }

    /// The interface under `typ` unless it is a type parameter, as
    /// Go's `asInterface`, which panics for no type.
    fn interface(&self, typ: Option<TypeId>) -> Option<(IfaceRef, Env)> {
        let Some(typ) = typ else {
            self.cx.fail();
            return None;
        };
        let at = In::plain(typ);
        if self.cx.is_type_param(at) {
            None
        } else {
            self.cx.interface(at)
        }
    }

    /// Whether the two are one type, before or behind their aliases.
    fn one(&self, x: Option<TypeId>, y: Option<TypeId>) -> bool {
        x == y || self.unalias(x) == self.unalias(y)
    }

    /// Runs `inside` one level deeper, or not at all where Go panics
    /// for the depth.
    fn deeper<F: FnOnce(&mut Self) -> bool>(&mut self, inside: F) -> bool {
        self.depth += 1;
        let within = self.depth <= DEEPEST;
        if !within {
            self.cx.fail();
        }
        let unified = within && inside(self);
        self.depth -= 1;
        unified
    }

    /// Go's `unifier.nify`.
    pub(crate) fn nify(
        &mut self,
        x: Option<TypeId>,
        y: Option<TypeId>,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        self.one(x, y) || self.deeper(|unifier| unifier.differing(x, y, mode, around))
    }

    /// Two types that are not one type.
    fn differing(
        &mut self,
        mut x: Option<TypeId>,
        mut y: Option<TypeId>,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        // A defined type goes second, and a bound type parameter first.
        if self.defined(x).is_some() || self.bound(y).is_some() {
            (x, y) = (y, x);
        }
        if !mode.exact()
            && let Some((named, _)) = self.defined(y)
            && self.written_out(x)
        {
            // A defined type is held against a type that is written
            // out by its underlying type.
            y = self.cx.under(In::plain(named)).map(|under| under.typ);
            if self.is_type_param(y) {
                // Go asserts that it is none.
                self.cx.fail();
            }
            if self.one(x, y) {
                return true;
            }
        }
        match (self.bound(x), self.bound(y)) {
            (Some(first), Some(second)) => {
                let (a, b) = (self.bindings.stands(first), self.bindings.stands(second));
                self.bindings.join(first, second) || self.nify(a, b, mode, around)
            }
            (Some(place), None) => self.inferred(place, y, mode, around),
            (None, _) => self.unbound(x, y, mode, around),
        }
    }

    /// Whether `x` is no defined type and no type parameter, and where
    /// interfaces are unified by their methods, no interface either.
    /// Go takes no type for a type that is written out and panics
    /// asking whether it is an interface.
    fn written_out(&self, x: Option<TypeId>) -> bool {
        let Some(typ) = self.unalias(x) else {
            if self.interfaces {
                self.cx.fail();
            }
            return true;
        };
        let literal = !matches!(
            self.cx.store().types.get(typ),
            Type::Named(_) | Type::TypeParam(_)
        );
        literal && !(self.interfaces && self.cx.interface(In::plain(typ)).is_some())
    }

    /// A type parameter of the unifier against `y`, which is none: it
    /// takes `y`, or the type it has unifies with `y`.
    fn inferred(
        &mut self,
        place: usize,
        y: Option<TypeId>,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        let Some(x) = self.bindings.stands(place) else {
            self.set(place, y);
            return true;
        };
        if !self.nify(Some(x), y, mode, around) {
            return false;
        }
        let (first, second) = (self.interface(Some(x)), self.interface(y));
        let (named, other) = (self.defined(Some(x)), self.defined(y));
        match (first, second) {
            (Some(_), Some(_)) if named.is_some() && other.is_some() => {
                // Two defined interfaces are to be identical.
                return same(&mut self.cx, Some(In::plain(x)), y.map(In::plain));
            }
            (Some(first), Some(second)) => {
                let methods =
                    |cx: &mut Compare<'_>, (at, env)| cx.interface_set(at, env).methods.len();
                if methods(&mut self.cx, first) != methods(&mut self.cx, second) {
                    return false;
                }
            }
            (None, None) => {}
            (Some(_), None) | (None, Some(_)) => return false,
        }
        if !mode.exact() && named.is_none() && (other.is_some() || self.directed(y)) {
            // A defined type says more than its underlying type, and
            // a channel with a direction more than one without.
            self.set(place, y);
        }
        true
    }

    /// Whether the type under `typ` is a channel with a direction.
    fn directed(&self, typ: Option<TypeId>) -> bool {
        let under = typ.and_then(|typ| self.cx.under(In::plain(typ)));
        let node = under.map(|under| self.cx.store().types.get(under.typ));
        matches!(node, Some(Type::Chan(chan)) if chan.dir != ChanDir::SendRecv)
    }

    /// Two types of which neither is a type parameter of the unifier.
    fn unbound(
        &mut self,
        mut x: Option<TypeId>,
        mut y: Option<TypeId>,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        if self.interfaces && !mode.exact() {
            match (self.interface(x), self.interface(y)) {
                (Some(first), Some(second)) => return loosely(self, first, second),
                (Some(interface), None) => return has_methods(self, interface, y, around),
                (None, Some(interface)) => return has_methods(self, interface, x, around),
                (None, None) => {}
            }
        }
        // A type parameter goes first.
        if self.is_type_param(y) {
            (x, y) = (y, x);
        }
        let Some(first) = self.unalias(x) else {
            return false;
        };
        let types = &self.cx.store().types;
        let other = self.unalias(y);
        match (types.get(first), other.map(|other| types.get(other))) {
            (Type::TypeParam(_), _) => {
                // The underlying type that its type set shares, as in
                // an assignment.
                let core = common(&mut self.cx, first);
                core.is_ok_and(|core| self.nify(Some(core), y, Mode::Assign, around))
            }
            (Type::Union(_), _) => {
                // Go panics for a kind of type it does not know.
                self.cx.fail();
                false
            }
            (Type::Named(_), Some(Type::Named(_))) => self.instances(first, other, mode, around),
            (Type::Interface(a), Some(Type::Interface(b))) => {
                exactly(self, (a, Env::NONE), (b, Env::NONE), around)
            }
            (node, Some(second)) => self.kinds(node, second, mode, around),
            (_, None) => false,
        }
    }

    /// Two types that are written out and no interfaces.
    fn kinds(&mut self, x: Type, y: Type, mode: Mode, around: Option<&Pair<'_>>) -> bool {
        let store = self.cx.store();
        let types = &store.types;
        let inner = mode.inside();
        match (x, y) {
            (Type::Struct(a), Type::Struct(b)) => matching_fields(store, a, b, true, |f, g| {
                self.nify(typ_of(store, f), typ_of(store, g), inner, around)
            }),
            (Type::Tuple(a), Type::Tuple(b)) => {
                let pool = &types.pools().objs;
                self.vars(a.of(pool), b.of(pool), mode, around)
            }
            (Type::Signature(a), Type::Signature(b)) => {
                self.signatures(types.signature(a), types.signature(b), inner, around)
            }
            // The direction of a channel counts only for two types
            // that are to be the same.
            _ => of_elements(x, y, mode.exact(), |a, b| {
                self.nify(Some(a), Some(b), inner, around)
            }),
        }
    }

    /// Two lists of variables: as many, with types that unify.
    fn vars(&mut self, x: &[ObjId], y: &[ObjId], mode: Mode, around: Option<&Pair<'_>>) -> bool {
        let store = self.cx.store();
        let mut pairs = x.iter().zip(y);
        x.len() == y.len()
            && pairs.all(|(&v, &w)| self.nify(typ_of(store, v), typ_of(store, w), mode, around))
    }

    /// Two function types. Their type parameters do not count.
    fn signatures(
        &mut self,
        x: Signature,
        y: Signature,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        let types = &self.cx.store().types;
        // Go unifies two lists as two types, one level deeper.
        let mut tuples = |a: Option<TypeId>, b: Option<TypeId>| {
            a == b
                || self.deeper(|unifier| unifier.vars(types.vars(a), types.vars(b), mode, around))
        };
        x.variadic == y.variadic && tuples(x.params, y.params) && tuples(x.results, y.results)
    }

    /// Two defined types: their type arguments unify and they were
    /// declared by one declaration.
    fn instances(
        &mut self,
        x: TypeId,
        y: Option<TypeId>,
        mode: Mode,
        around: Option<&Pair<'_>>,
    ) -> bool {
        let store = self.cx.store();
        let (Some((_, first)), Some((_, second))) = (self.defined(Some(x)), self.defined(y)) else {
            return false;
        };
        let (targs, others) = (type_args(store, first), type_args(store, second));
        let mut pairs = targs.iter().zip(others);
        targs.len() == others.len()
            && pairs.all(|(&a, &b)| self.nify(Some(a), Some(b), mode, around))
            && same_origin(store, first, second)
    }
}
