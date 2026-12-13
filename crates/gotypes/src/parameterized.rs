//! Whether a type has one of some type parameters inside: Go's
//! `isParameterized`.

use crate::compare::{Compare, Env};
use crate::id::{IfaceRef, TypeId};
use crate::inside::{any_inside, is_leaf, typ_of};
use crate::nesting::Nesting;
use crate::types::Type;
use crate::under::unalias;

/// What a walk has met. One of these serves walk after walk, so that
/// its lists are allocated once.
#[derive(Default)]
pub struct Met {
    /// The types that were entered. One that is met again is not
    /// entered again.
    seen: Nesting,
    /// Those of them that have a type parameter inside. An interface
    /// asks term after term, so such a type can be met again.
    with: Vec<TypeId>,
}

/// One walk through a type: Go's `tpWalker`.
struct Walk<'a, 'c, 's> {
    cx: &'c mut Compare<'s>,
    tparams: &'a [TypeId],
    met: &'a mut Met,
}

impl Walk<'_, '_, '_> {
    /// Whether `typ` has one of the type parameters inside. A type that
    /// is met inside itself has none there.
    fn typ(&mut self, typ: Option<TypeId>) -> bool {
        let Some(typ) = typ else {
            // Go panics for what is no type.
            self.cx.fail();
            return false;
        };
        let store = self.cx.store();
        if is_leaf(store, typ) {
            return false;
        }
        let node = store.types.get(typ);
        if matches!(node, Type::TypeParam(_)) {
            return self.tparams.contains(&typ);
        }
        if !self.met.seen.insert(typ) {
            return self.met.with.contains(&typ);
        }
        let found = self.inside(typ, node);
        if found {
            self.met.with.push(typ);
        }
        found
    }

    fn inside(&mut self, typ: TypeId, node: Type) -> bool {
        let store = self.cx.store();
        if matches!(node, Type::Alias(_)) {
            return self.typ(Some(unalias(store, typ)));
        }
        if let Type::Tuple(vars) = node {
            let vars = vars.of(&store.types.pools().objs);
            return vars.iter().any(|&var| self.typ(typ_of(store, var)));
        }
        if let Type::Interface(at) = node {
            return self.interface(at);
        }
        if matches!(node, Type::Union(_)) {
            // Go panics for a kind of type it does not know.
            self.cx.fail();
        }
        any_inside(store, node, |inner| self.typ(inner))
    }

    /// An interface has a type parameter inside when a method of its
    /// type set has, or when every term of it has.
    fn interface(&mut self, at: IfaceRef) -> bool {
        let store = self.cx.store();
        let set = self.cx.interface_set(at, Env::NONE);
        let mut methods = set.methods.iter();
        if methods.any(|method| self.typ(typ_of(store, method.obj))) {
            return true;
        }
        let terms = set.terms.terms();
        !terms.is_empty() && terms.iter().all(|term| self.typ(Some(term.at.typ)))
    }
}

/// Whether the type `typ` has one of `tparams` inside, as Go's
/// `isParameterized`: a defined type has by its type arguments only.
/// `met` is room for the walk, and what an earlier walk left there
/// does not count.
pub fn parameterized(cx: &mut Compare<'_>, met: &mut Met, tparams: &[TypeId], typ: TypeId) -> bool {
    met.seen.clear();
    met.with.clear();
    let mut walk = Walk { cx, tparams, met };
    walk.typ(Some(typ))
}

/// Whether the type `typ` has one of `tparams` inside, as Go's
/// `isParameterized`, asked of a store that may have instances to
/// expand. `None` where Go panics.
pub fn is_parameterized(
    store: &mut crate::store::Store,
    tparams: &[TypeId],
    typ: TypeId,
) -> Option<bool> {
    crate::expand::settled(store, |store| {
        let mut cx = Compare::new(store);
        let has = parameterized(&mut cx, &mut Met::default(), tparams, typ);
        (!cx.broken()).then_some(has)
    })
}
