//! The types, objects, scopes and packages of Go programs, as Go's
//! `go/types` represents them, and the universe.
//!
//! Everything a type check makes is in a [`Store`] and is named by a
//! 4-byte id. See the `CLAUDE.md` of the crate for the design.

mod basic;
mod construct;
mod declare;
mod id;
mod names;
mod nesting;
mod object;
mod objstring;
mod package;
mod scope;
mod store;
#[cfg(test)]
mod tests;
mod types;
mod typestring;
mod under;

pub use basic::{Basic, Info};
pub use construct::{
    add_method, new_alias, new_interface, new_named, new_signature, new_struct, new_type_param,
    set_constraint, set_type_params, set_underlying,
};
pub use declare::{
    id, innermost, insert, lookup_parent, name, names, new_package, new_scope, path,
};
pub use id::{
    AliasRef, ConstRef, IfaceRef, List, NamedRef, ObjId, PkgId, ScopeId, SigRef, TypeId, append,
    extend,
};
pub use names::{BuildMix, Mix, Name, Names};
pub use object::{Builtin, ObjKind, Object, Objects, VarKind};
pub use objstring::{full_name, is_alias, object_string};
pub use package::{Package, Packages};
pub use scope::{Scope, Scopes};
pub use store::{Store, Universe};
pub use types::{
    Alias, Array, Chan, ChanDir, Interface, Len, Map, Named, Pools, Signature, Struct, Term, Type,
    TypeParam, Types,
};
pub use typestring::{Qualifier, type_string, write_signature, write_type, write_type_params};
pub use under::{as_named, unalias, under};
