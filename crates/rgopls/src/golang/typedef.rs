//! Where the type of a selection in a Go file is declared: gopls's
//! `golang.TypeDefinition`, as far as the file and what the checker
//! found in it say. `serve::definition` finds the places of the names.

use gocheck::FileInfo;
use gosyntax::ast::{Expr, ExprId, Node, Tree};
use gotypes::{ObjId, Store, Type, TypeId};
use protocol::{MapError, Range};

use super::File;
use super::find::innermost;
use super::objects::{self, switched};

/// What the type of a selection names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// The names of types, as gopls's `typeToObjects` finds them.
    Names(Vec<ObjId>),
    /// No expression around the selection has a type.
    Untyped,
    /// The type, which names no type.
    Nameless(TypeId),
}

/// The names of types that gopls's `typeToObjects` finds for `typ`.
///
/// Those are the defined type or alias it is, the names of its
/// element, of the results of a function, of each part of a tuple, or
/// of the universe for a basic type.
#[must_use]
pub fn type_names(store: &Store, typ: TypeId) -> Vec<ObjId> {
    let one = |obj: Option<ObjId>| obj.into_iter().collect();
    match store.types.get(typ) {
        Type::Alias(at) => one(store.types.alias(at).map(|alias| alias.obj)),
        Type::Named(at) => one(store.types.named(at).map(|named| named.obj)),
        Type::Pointer(elem) | Type::Slice(elem) => type_names(store, elem),
        Type::Array(array) => type_names(store, array.elem),
        Type::Chan(chan) => type_names(store, chan.elem),
        Type::Tuple(_) => store
            .types
            .vars(Some(typ))
            .iter()
            .filter_map(|&var| store.objects.get(var)?.typ)
            .flat_map(|typ| type_names(store, typ))
            .collect(),
        Type::Signature(signature) => {
            let results = store.types.signature(signature).results;
            results.map_or_else(Vec::new, |results| type_names(store, results))
        }
        Type::Basic(basic) => {
            let name = store.names.find(basic.name());
            // Every name of a basic type in the universe is that of a
            // type.
            one(name.and_then(|name| store.scopes.lookup(store.universe.scope, name)))
        }
        Type::Map(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Interface(_) => Vec::new(),
    }
}

/// The type of the expression `x`, as gopls asks for it: the type of
/// the object of a name, else the type the checker recorded.
fn type_of(info: &FileInfo, store: &Store, x: ExprId) -> Option<TypeId> {
    if let Expr::Ident(id) = x.kind() {
        let obj = objects::object_of(info, id)?;
        return store.objects.get(obj)?.typ;
    }
    info.type_of(x).map(|typed| typed.typ)
}

/// The type of the innermost expression around the selection that
/// has one. The name `v` of `switch v := x.(type)` stands for `x`.
fn innermost_type(tree: &Tree, info: &FileInfo, store: &Store, path: &[Node]) -> Option<TypeId> {
    path.iter().enumerate().rev().find_map(|(at, &node)| {
        let Node::Expr(x) = node else {
            return None;
        };
        let switch = at.checked_sub(2).and_then(|up| path.get(up));
        let guarded = match switch {
            Some(&Node::Stmt(stmt)) => switched(tree, stmt)
                .filter(|switch| matches!(x.kind(), Expr::Ident(id) if id == switch.name)),
            _ => None,
        };
        type_of(info, store, guarded.map_or(x, |switch| switch.x))
    })
}

/// What the type of the selection `selection` of `file` names.
///
/// # Errors
///
/// gopls's, when the selection is not in the file.
pub fn of(
    file: &File,
    info: &FileInfo,
    store: &Store,
    selection: Range,
) -> Result<Typed, MapError> {
    let (start, end) = file.positions(selection)?;
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), start, end);
    let Some(typ) = innermost_type(tree, info, store, &path) else {
        return Ok(Typed::Untyped);
    };
    let names = type_names(store, typ);
    Ok(if names.is_empty() {
        Typed::Nameless(typ)
    } else {
        Typed::Names(names)
    })
}
