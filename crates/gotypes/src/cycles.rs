//! The types that inference found and that are inside themselves by
//! what the type parameters stand for: Go's `killCycles`.

use crate::id::TypeId;
use crate::inside::{any_inside, typ_of};
use crate::nesting::Nesting;
use crate::store::Store;
use crate::types::Type;
use crate::under::unalias;

/// One walk through the types: Go's `cycleFinder`.
struct Finder<'a> {
    store: &'a Store,
    tparams: &'a [TypeId],
    inferred: &'a mut [Option<TypeId>],
    /// The types the walk is inside.
    path: Nesting,
    /// Whether Go panics.
    broken: bool,
}

impl Finder<'_> {
    /// The place of `typ` among the type parameters.
    fn place(&self, typ: TypeId) -> Option<usize> {
        self.tparams.iter().position(|&tparam| tparam == typ)
    }

    fn typ(&mut self, typ: Option<TypeId>) {
        let Some(typ) = typ.map(|typ| unalias(self.store, typ)) else {
            // Go panics for what is no type.
            self.broken = true;
            return;
        };
        let node = self.store.types.get(typ);
        if self.path.has(typ) {
            // A type parameter that is met inside itself has no type.
            let again = self.place(typ);
            if let Some(slot) = again.and_then(|place| self.inferred.get_mut(place)) {
                *slot = None;
            }
            return;
        }
        self.path.push(typ);
        self.inside(typ, node);
        self.path.pop();
    }

    fn inside(&mut self, typ: TypeId, node: Type) {
        let store = self.store;
        let pools = store.types.pools();
        // Go panics for a kind of type it does not know.
        self.broken |= matches!(node, Type::Tuple(_));
        if let Type::Union(terms) = node {
            for term in terms.of(&pools.terms) {
                self.typ(Some(term.typ));
            }
        }
        if let Type::Interface(at) = node {
            let interface = store.types.interface(at);
            for &method in interface.methods.of(&pools.objs) {
                self.typ(typ_of(store, method));
            }
            for &embedded in interface.embeddeds.of(&pools.types) {
                self.typ(Some(embedded));
            }
        }
        if matches!(node, Type::TypeParam(_)) {
            // What the type parameter stands for is inside it.
            let stands = self.place(typ).and_then(|place| self.inferred.get(place));
            if let Some(&Some(stands)) = stands {
                self.typ(Some(stands));
            }
        }
        any_inside(store, node, |inner| {
            self.typ(inner);
            false
        });
    }
}

/// Takes the type away from each of `tparams` whose type in `inferred`
/// leads back to the type parameter, as Go's `killCycles`. `false`
/// where Go panics.
pub fn kill_cycles(store: &Store, tparams: &[TypeId], inferred: &mut [Option<TypeId>]) -> bool {
    let mut finder = Finder {
        store,
        tparams,
        inferred,
        path: Nesting::default(),
        broken: false,
    };
    for &tparam in tparams {
        finder.typ(Some(tparam));
    }
    !finder.broken
}
