//! The implementations of what a selection names: gopls's
//! `golang/implementation.go` as far as one file and what the checker
//! found in it say. `serve::implementation` searches the packages.
//!
//! - `funcs.rs` is gopls's `implFuncs`, the implementations by
//!   function types.
//! - `local.rs` is gopls's `localImplementations`, the search of a
//!   package with its types.
//! - `msets.rs` is gopls's `cache/methodsets`, the search of the
//!   method sets of a package by their fingerprints.
//! - `fingerprint.rs` is gopls's `util/fingerprint`.
//! - `unify.rs` is gopls's `unify` of two types.

pub mod fingerprint;
pub mod funcs;
pub mod local;
pub mod msets;
pub mod unify;

use gocheck::FileInfo;
use gosyntax::ast::{Expr, Node};
use gotypes::{ObjId, ObjKind, Store, Type, TypeId};
use protocol::Range;

use super::File;
use super::find::innermost;

/// gopls's `ErrNoIdentFound`.
pub const NO_IDENTIFIER: &str = "no identifier found";

/// Which ways a type may relate to the query type: gopls's
/// `methodsets.TypeRelation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relation(u8);

impl Relation {
    /// The types the query type implements.
    pub const SUPERTYPE: Self = Self(1);
    /// The types that implement the query type.
    pub const SUBTYPE: Self = Self(2);
    /// Either way, as a search for references asks.
    pub const EITHER: Self = Self(3);

    /// Whether `self` holds `other`.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// The relation of an implementations query: the types an
    /// interface is implemented by, and the interfaces a concrete type
    /// implements.
    #[must_use]
    pub fn of(store: &Store, typ: TypeId) -> Self {
        if gotypes::is_interface(store, typ) {
            Self::SUBTYPE
        } else {
            Self::SUPERTYPE
        }
    }
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// gopls's error.
    Said(String),
    /// gopls fails in a way that is not built: a bug report, a panic
    /// or a place it cannot name.
    Odd,
}

/// What a query asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Functions or function types, in the package of the file.
    Funcs(funcs::Sought),
    /// The types or methods that relate to a type or method.
    Object(ObjId),
}

/// The type of a query, and its method for a query about a method.
pub type TypeOrMethod = (TypeId, Option<ObjId>);

/// The kinds of object that no query is about.
macro_rules! no_query {
    () => {
        ObjKind::PkgName { .. }
            | ObjKind::Const(_)
            | ObjKind::Var { .. }
            | ObjKind::Label { .. }
            | ObjKind::Builtin(_)
            | ObjKind::Nil
    };
}

/// The type, and the method for a method, of a query about `obj`:
/// gopls's `typeOrMethod`. Nothing for an object of another kind.
#[must_use]
pub fn type_or_method(store: &Store, obj: ObjId) -> Option<TypeOrMethod> {
    let object = store.objects.get(obj)?;
    match object.kind {
        ObjKind::TypeName => Some((object.typ?, None)),
        ObjKind::Func { .. } => {
            let Type::Signature(at) = store.types.get(object.typ?) else {
                return None;
            };
            let recv = store.types.signature(at).recv?;
            Some((type_of_object(store, recv)?, Some(obj)))
        }
        no_query!() => None,
    }
}

/// The type of the object `obj`.
pub fn type_of_object(store: &Store, obj: ObjId) -> Option<TypeId> {
    store.objects.get(obj)?.typ
}

/// gopls's name for the kind of `kind`, as its type in `go/types`.
const fn kind_name(kind: ObjKind) -> &'static str {
    match kind {
        ObjKind::PkgName { .. } => "pkgname",
        ObjKind::Const(_) => "const",
        ObjKind::TypeName => "typename",
        ObjKind::Var { .. } => "var",
        ObjKind::Func { .. } => "func",
        ObjKind::Label { .. } => "label",
        ObjKind::Builtin(_) => "builtin",
        ObjKind::Nil => "nil",
    }
}

/// What the selection `selection` of `file` asks for: gopls's
/// `implFuncs` first, then its `implementsObj`.
///
/// # Errors
///
/// gopls's, for a selection outside the file, on no name, on a name
/// of no type or method, and on a `(` of a call that is not dynamic.
pub fn asked(
    file: &File,
    info: &FileInfo,
    store: &Store,
    selection: Range,
) -> Result<Asked, Refused> {
    let (start, end) = file
        .positions(selection)
        .map_err(|error| Refused::Said(error.to_string()))?;
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), start, end);
    let cx = funcs::Checked { tree, info, store };
    if let Some(sought) = funcs::sought(cx, &path, (start, end)) {
        return sought.map(Asked::Funcs);
    }
    let Some(Node::Expr(x)) = path.last().copied() else {
        return Err(Refused::Said(NO_IDENTIFIER.to_owned()));
    };
    let Expr::Ident(ident) = x.kind() else {
        return Err(Refused::Said(NO_IDENTIFIER.to_owned()));
    };
    let name = String::from_utf8_lossy(tree.get(ident).name(file.src())).into_owned();
    // Uses come first, so that `T` of `struct{ T }` is the type.
    let def = info.def(ident).and_then(gocheck::Declared::object);
    let Some(obj) = info.use_of(ident).or(def) else {
        return Err(Refused::Said(format!("{name} denotes unknown object")));
    };
    let Some(object) = store.objects.get(obj) else {
        return Err(Refused::Odd);
    };
    match object.kind {
        ObjKind::TypeName => Ok(Asked::Object(obj)),
        ObjKind::Func { .. } if type_or_method(store, obj).is_some() => Ok(Asked::Object(obj)),
        ObjKind::Func { .. } => Err(Refused::Said(format!(
            "{name} is a function, not a method (query at 'func' token to find matching signatures)"
        ))),
        no_query!() => Err(Refused::Said(format!(
            "{name} is a {}, not a type",
            kind_name(object.kind)
        ))),
    }
}
