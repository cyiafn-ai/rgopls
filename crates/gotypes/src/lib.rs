//! The types, objects, scopes and packages of Go programs, as Go's
//! `go/types` represents them, and the universe.
//!
//! Everything a type check makes is in a [`Store`] and is named by a
//! 4-byte id. See the `CLAUDE.md` of the crate for the design.

mod arena;
mod basic;
mod bindings;
mod causes;
mod commonunder;
mod compare;
mod construct;
mod cycles;
mod declare;
mod embedded;
mod expand;
mod exprstring;
mod id;
mod identical;
mod ids;
mod implements;
mod infer;
mod inferunify;
mod inside;
mod instance;
mod instantiate;
mod late;
mod lookup;
mod methods;
mod methodset;
mod missing;
mod names;
mod nesting;
mod object;
mod objstring;
mod package;
mod parameterized;
mod path;
mod predicates;
mod scope;
mod selection;
mod sizes;
mod store;
mod subst;
mod terms;
#[cfg(test)]
mod tests;
mod tparams;
mod typehash;
mod types;
mod typeset;
mod typesteps;
mod typestring;
mod under;
mod unify;
mod unifyfaces;
mod uninferred;
mod watch;

pub use arena::{Pools, Types};
pub use basic::{Basic, Info};
pub use causes::{missing_cause, unmet_cause};
pub use commonunder::{NoCommon, common_under, common_under_if};
pub use compare::{Env, In};
pub use construct::{
    add_method, bind_type_params, fill_interface, new_alias, new_interface, new_named,
    new_signature, new_struct, new_type_param, set_constraint, set_type_params, set_underlying,
};
pub use declare::{
    id, innermost, insert, lookup_parent, name, names, new_package, new_scope, path,
};
pub use expand::{expand, fulfil, settled, unpack};
pub use exprstring::{expr_string, write_expr};
pub use id::{
    AliasRef, ConstRef, CtxId, IfaceRef, InstRef, List, NamedRef, ObjId, PkgId, ScopeId, SigRef,
    TypeId, append, extend,
};
pub use identical::{at_once as identical_at_once, identical, identical_ignore_tags};
pub use ids::{Ids, same_id, same_pkg};
pub use implements::{
    Rule, Unmet, assertable_to, assertion_lacks, implements, pointer_implements, satisfies, unmet,
};
pub use infer::{Argument, ArgumentKind, Call, Inferred, infer};
pub use instance::{Checking, Instance, Instances, Need};
pub use instantiate::{
    Refused, hashes, instance, instance_of, instantiate, instantiate_checked, new_context, verify,
};
pub use late::{
    declare_alias, declare_named, declare_type_param, resolve_alias, resolve_under, resolved_under,
    set_bound, set_rhs, settle_bound, settle_declared,
};
pub use lookup::{Lookup, deref, lookup_any_case, lookup_field_or_method, lookup_impl};
pub use methods::{expand_method, num_methods};
pub use methodset::{MethodSet, method_set, pointer_method_set};
pub use missing::{Missing, Why, missing_method};
pub use names::{BuildMix, Mix, Name, Names};
pub use object::{Builtin, ObjKind, Object, Objects, VarKind};
pub use objstring::{
    full_name, func_string, is_alias, method_string, object_string, object_string_as,
};
pub use package::{Package, Packages};
pub use parameterized::is_parameterized;
pub use path::Path;
pub use predicates::{
    all_basic, comparable, default_type, has_name, has_nil, incomparable_field, is_basic,
    is_generic, is_interface, is_type_lit, is_type_param, is_typed, is_untyped_numeric, is_valid,
    max_type, specific_terms,
};
pub use scope::{Scope, Scopes};
pub use selection::{Selection, SelectionKind, lookup_selection, selection_string};
pub use sizes::{Sizes, is_empty_array, is_endless};
pub use store::{Store, Universe};
pub use subst::{rename_tparams, substitute};
pub use terms::{Terms, Typed, overlapping_term};
pub use tparams::type_params;
pub use types::{
    Alias, Array, Chan, ChanDir, Interface, Len, Map, Named, Places, Signature, Struct, Term, Type,
    TypeParam,
};
pub use typeset::{Method, TypeSet, has_empty_type_set, settle_type_set, type_set};
pub use typestring::{
    Qualifier, Spelling, type_string, write_signature, write_type, write_type_params,
};
pub use under::{as_named, unalias, under};
pub use unify::{Mode, Unifier};
pub use uninferred::{Known, Uninferred, Wording};
pub use watch::{Found, Watch};
