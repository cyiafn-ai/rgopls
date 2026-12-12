//! Declarations in the body of a function: Go's `declStmt`.

use goconstant::make_int64;
use gosyntax::ast::{Decl as DeclKind, DeclId, Id, TypeSpec, ValueSpec};
use gotypes::{ObjId, VarKind};

use crate::built::Unchecked;
use crate::checker::Checker;
use crate::decl::{const_decl, on_path, type_decl, var_decl};
use crate::declinfo::{Decl, Declares};
use crate::delayed::process_delayed;
use crate::report::span;
use crate::resolve::{Origin, Walked, ident_text, new_object, new_var, push_decl, walk_specs};
use crate::scope::declare;

/// Checks the declaration `decl` in a body and declares what it
/// declares in the block: Go's `declStmt`. A constant or a variable
/// is seen from the end of its spec on, so its value cannot refer to
/// it.
pub fn decl_stmt(check: &mut Checker<'_>, decl: DeclId) {
    let DeclKind::Gen(decl) = decl.kind() else {
        return;
    };
    walk_specs(check, decl, |check, walked| match walked {
        Walked::Const(spec, origin, what) => local_consts(check, spec, &origin, what),
        Walked::Var(spec) => local_vars(check, spec),
        Walked::Type(spec) => local_type(check, spec),
        // The parser reads no import in a body.
        Walked::Import(_) => check.decline(Unchecked::Syntax),
    });
}

/// Declares the type of the spec `id` in the block, seen from its
/// name on, and checks it with the type on the path of the
/// declarations being checked, as Go's `push` makes it grey.
fn local_type(check: &mut Checker<'_>, id: Id<TypeSpec>) {
    let spec: TypeSpec = check.tree().get(id);
    let name = ident_text(check, spec.name);
    let what = Declares::Type(spec.assign);
    let obj = new_object(check, (spec.name, name), what);
    let pos = span(check, spec.name).pos;
    declare(check, check.env.scope, Some(spec.name), obj, pos);
    let decl = Decl {
        obj,
        file: check.env.file,
        typ: Some(spec.ty),
        init: None,
        what,
        on_path: false,
        deps: Vec::new(),
    };
    let at = push_decl(check, decl);
    on_path(check, at, true);
    type_decl(check, obj, spec.ty, spec.assign);
    on_path(check, at, false);
}

/// Checks and declares the constants of `spec`, which take their
/// type and values from `origin`.
fn local_consts(check: &mut Checker<'_>, id: Id<ValueSpec>, origin: &Origin, what: Declares) {
    let Declares::Const { inherited, iota } = what else {
        return;
    };
    let top = check.delayed.len();
    let tree = check.tree();
    let spec: ValueSpec = tree.get(id);
    let (names, values) = (tree.list(spec.names), tree.list(origin.spec.values));
    let mut lhs = Vec::with_capacity(names.len());
    for (at, &ident) in names.iter().enumerate() {
        let name = ident_text(check, ident);
        let obj = new_object(check, (ident, name), what);
        lhs.push(obj);
        let (outer_iota, outer_errpos) = (check.env.iota.take(), check.env.errpos.take());
        check.env.iota = Some(make_int64(i64::from(iota)));
        const_decl(check, obj, origin.typ, (values.get(at).copied(), inherited));
        check.env.iota = outer_iota;
        check.env.errpos = outer_errpos;
    }
    process_delayed(check, top);
    declare_all(check, id, &lhs);
}

/// Checks and declares the variables of the spec `id`.
fn local_vars(check: &mut Checker<'_>, id: Id<ValueSpec>) {
    let top = check.delayed.len();
    let tree = check.tree();
    let spec: ValueSpec = tree.get(id);
    let (names, values) = (tree.list(spec.names), tree.list(spec.values));
    let lhs: Vec<ObjId> = names
        .iter()
        .map(|&ident| {
            let name = ident_text(check, ident);
            let pos = span(check, ident).pos;
            let name = check.store.names.intern(name);
            new_var(check, VarKind::Local, pos, name)
        })
        .collect();
    for (at, &obj) in lhs.iter().enumerate() {
        let shared = values.len() == 1 && names.len() != 1;
        let init = if shared {
            values.first()
        } else {
            values.get(at)
        };
        let group = shared.then_some(lhs.as_slice());
        var_decl(check, obj, spec.ty, init.copied(), group);
        if values.len() == 1 {
            break;
        }
    }
    process_delayed(check, top);
    declare_all(check, id, &lhs);
}

/// Declares the objects `lhs` of the names of the spec `id` in the
/// block, seen from the end of the spec on.
fn declare_all(check: &mut Checker<'_>, id: Id<ValueSpec>, lhs: &[ObjId]) {
    let tree = check.tree();
    let names = tree.list(tree.get(id).names);
    let end = span(check, id).end;
    let scope = check.env.scope;
    for (&ident, &obj) in names.iter().zip(lhs) {
        declare(check, scope, Some(ident), obj, end);
    }
}
