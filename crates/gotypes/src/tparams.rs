//! Lists of type parameters: whose they are and how Go writes them.

use crate::id::{List, TypeId};
use crate::store::Store;
use crate::types::Type;

/// The type parameters of the defined type or alias `typ`, as Go's
/// `TypeParams`: an instance has those of what it was made from.
#[must_use]
pub fn type_params(store: &Store, typ: TypeId) -> List<TypeId> {
    let types = &store.types;
    let node = types.get(typ);
    if let Type::Named(at) = node {
        let Some(named) = types.named(at) else {
            return List::EMPTY;
        };
        let inst = named.inst.and_then(|inst| store.instances.get(inst));
        inst.map_or(named.tparams, |inst| type_params(store, inst.orig))
    } else if let Type::Alias(at) = node {
        types.alias(at).map_or(List::EMPTY, |alias| alias.tparams)
    } else if let Type::Signature(at) = node {
        types.signature(at).tparams
    } else {
        List::EMPTY
    }
}

/// A piece of a list of type parameters as Go writes it.
#[derive(Debug, Clone, Copy)]
pub enum Piece {
    /// A type parameter.
    Param(TypeId),
    /// The constraint of the type parameters since the last one.
    Bound(Option<TypeId>),
}

/// Gives the pieces of the type parameters `tparams` to `visit`, in the
/// order of Go's `tParamList`. Neighbours with one constraint share it:
/// `[P, Q any]`.
pub fn type_param_pieces<F: FnMut(Piece)>(store: &Store, tparams: List<TypeId>, mut visit: F) {
    let mut previous = None;
    for (index, &param) in tparams.of(&store.types.pools().types).iter().enumerate() {
        let bound = if let Type::TypeParam(param) = store.types.get(param) {
            param.bound
        } else {
            None
        };
        if index > 0 && bound != previous {
            visit(Piece::Bound(previous));
        }
        previous = bound;
        visit(Piece::Param(param));
    }
    if previous.is_some() {
        visit(Piece::Bound(previous));
    }
}
