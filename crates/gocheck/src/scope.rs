//! Declaring an object in a scope: Go's `declare`, and the error for
//! a name that is declared twice.

use gosyntax::ast::{Id, Ident, Pos};
use gotypes::{Name, ObjId, ScopeId, insert};

use crate::checker::Checker;
use crate::code::Code;
use crate::report::{Span, at_obj, report};

/// Reports that `obj`, at `at`, has the name of `other`. `block` is
/// what Go says after `redeclared`. Where the other one is declared
/// is said only if it has a place, as by Go's `addAltDecl`.
pub fn redeclared(check: &mut Checker<'_>, at: Span, (obj, other): (ObjId, ObjId), block: &str) {
    let name = check.name_of(obj);
    let mut parts = vec![(at, format!("{name} redeclared{block}"))];
    let other = at_obj(check, other);
    if other.pos.is_valid() {
        parts.push((other, format!("other declaration of {name}")));
    }
    report(check, Code::DuplicateDecl, false, &parts);
}

/// Declares `obj` in `scope`, where it is seen from `scope_pos` on,
/// and notes that `ident` declares it, if there is one: Go's
/// `declare`. A short variable declaration notes its identifiers
/// itself.
///
/// An object whose name is taken stays out of the scope and no
/// identifier declares it. The blank name is in no scope.
pub fn declare(
    check: &mut Checker<'_>,
    scope: ScopeId,
    ident: Option<Id<Ident>>,
    obj: ObjId,
    scope_pos: Pos,
) {
    let blank = check
        .store
        .objects
        .get(obj)
        .is_none_or(|object| object.name == Name::BLANK);
    if !blank {
        if let Some(other) = insert(check.store, scope, obj) {
            let at = at_obj(check, obj);
            redeclared(check, at, (obj, other), " in this block");
            return;
        }
        if let Some(object) = check.store.objects.get_mut(obj) {
            object.scope_pos = scope_pos;
        }
    }
    if let Some(ident) = ident
        && let Some(info) = check.found()
    {
        info.record_def(ident, Some(obj));
    }
}
