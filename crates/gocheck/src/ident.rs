//! Names as written: Go's `ident` of `typexpr.go`, and `use`.

use gosyntax::ast::{ExprId, Id, Ident, Pos, unparen};
use gotypes::{Basic, ObjId, ObjKind, ScopeId, TypeId, VarKind, is_valid, lookup_parent};

use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{decl_of, obj_decl, type_of};
use crate::expr::{expr_or_type, raw_expr};
use crate::instances::{generic_function, generic_function_named};
use crate::operand::{Mode, Operand};
use crate::report::{error, span};
use crate::resolve::ident_text;
use crate::version::Since;

/// What Go calls an object that is no type where a type is wanted:
/// Go's `objectKind`. No declaration that is built makes an object of
/// a kind that has no text here.
const fn object_kind(kind: ObjKind) -> &'static str {
    match kind {
        ObjKind::Const(_) => "constant",
        ObjKind::Var { kind, .. } => match kind {
            VarKind::Package => "package-level variable",
            VarKind::Local => "local variable",
            VarKind::Recv => "receiver",
            VarKind::Param => "parameter",
            VarKind::Result => "result variable",
            VarKind::Field => "struct field",
        },
        // A method is in no scope, so a name finds a function.
        ObjKind::Func { .. } => "function",
        ObjKind::Builtin(_) => "built-in function",
        ObjKind::Nil => "untyped nil",
        ObjKind::PkgName { .. } => "package name",
        ObjKind::TypeName | ObjKind::Label { .. } => "",
    }
}

/// The object that the name `name` stands for where the checker
/// is: Go's `lookup`.
pub fn lookup(check: &Checker<'_>, name: &str) -> Option<ObjId> {
    lookup_scope(check, name).map(|(_, obj)| obj)
}

/// The scope that declares the name `name` where the checker is,
/// and the object it stands for: Go's `lookupScope`.
pub fn lookup_scope(check: &Checker<'_>, name: &str) -> Option<(ScopeId, ObjId)> {
    let name = check.store.names.find(name)?;
    lookup_parent(check.store, check.env.scope, name, Pos::NONE)
}

/// Notes that the value being declared refers to the object
/// `to` of the package scope: Go's `addDeclDep`.
pub fn add_decl_dep(check: &mut Checker<'_>, to: ObjId) {
    let (Some(from), Some(to)) = (check.env.decl, decl_of(check, to)) else {
        return;
    };
    let to = u32::try_from(to).unwrap_or(u32::MAX);
    if let Some(from) = check.decls.get_mut(from)
        && from.deps.last() != Some(&to)
    {
        from.deps.push(to);
    }
}

/// Notes that the variable `obj` of the kind `kind` is used, if it
/// is one that must be: Go's `usedVars`. Only a local variable is
/// asked whether it is used, so only one is noted.
pub fn mark_used(check: &mut Checker<'_>, obj: ObjId, kind: ObjKind) {
    if let ObjKind::Var {
        kind: VarKind::Local,
        ..
    } = kind
    {
        check.used.insert(obj);
    }
}

/// Checks the identifier `id` as an operand, or as a type with
/// `want_type`: Go's `ident`. The operand comes in invalid and the
/// caller gives it its expression.
pub fn ident(check: &mut Checker<'_>, x: &mut Operand, id: Id<Ident>, want_type: bool) {
    // A selector has looked up the name before its dot already. The
    // text of the name is read only where it is needed.
    let found = match check.looked_up.take() {
        Some((at, found)) if at == id => Some(found),
        Some(_) | None => lookup_scope(check, ident_text(check, id)),
    };
    let Some((scope, obj)) = found else {
        // The parser gives no name that Go would not call one.
        let name = ident_text(check, id);
        let (code, msg) = if name == "_" {
            (
                Code::InvalidBlank,
                "cannot use _ as value or type".to_owned(),
            )
        } else {
            (Code::UndeclaredName, format!("undefined: {name}"))
        };
        error(check, span(check, id), code, msg);
        return;
    };
    let (any, comparable) = (check.store.universe.any, check.store.universe.comparable);
    if (obj == any || obj == comparable)
        && !check.verify_version(
            span(check, id),
            Since::Go1_18,
            &format!("predeclared {}", ident_text(check, id)),
        )
    {
        return;
    }
    if let Some(info) = check.found() {
        info.record_use(id, obj);
    }
    let Some(object) = check.store.objects.get(obj) else {
        return;
    };
    let (kind, declared) = (object.kind, object.name);
    if want_type && kind != ObjKind::TypeName {
        let name = ident_text(check, id);
        let msg = format!("{name} ({}) is not a type", object_kind(kind));
        error(check, span(check, id), Code::NotAType, msg);
        if matches!(kind, ObjKind::Func { .. }) {
            generic_function_named(check, obj);
        }
        mark_used(check, obj, kind);
        return;
    }
    // A type of the package that is wanted as a type is asked also
    // when it has its type, which finds a type inside itself.
    if (type_of(check, obj).is_none() || (want_type && kind == ObjKind::TypeName))
        && let Some(decl) = decl_of(check, obj)
    {
        obj_decl(check, decl);
    }
    let typ = type_of(check, obj).unwrap_or(Basic::Invalid.id());
    // A name that a dot import brought uses that import.
    if let Some(dot) = check.imports.dot(scope, declared) {
        check.used.insert(dot);
    }
    if let ObjKind::PkgName { .. } = kind {
        let name = ident_text(check, id);
        let msg = format!("use of package {name} not in selector");
        return error(check, span(check, id), Code::InvalidPkgUse, msg);
    }
    operand_of(check, x, (id, obj, kind), typ);
}

/// Makes `x` the operand that the object `obj` of the type `typ`
/// is: the second half of Go's `ident`.
fn operand_of(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (id, obj, kind): (Id<Ident>, ObjId, ObjKind),
    typ: TypeId,
) {
    match kind {
        ObjKind::Const(_) => {
            add_decl_dep(check, obj);
            if !is_valid(check.store, typ) {
                return;
            }
            let val = if obj == check.store.universe.iota {
                check.env.iota.as_ref()
            } else {
                check.store.objects.value(obj)
            };
            let Some(val) = val else {
                let msg = "cannot use iota outside constant declaration".to_owned();
                error(check, span(check, id), Code::InvalidIota, msg);
                return;
            };
            x.val = val.clone();
            x.mode = Mode::Constant;
        }
        ObjKind::Var { .. } => {
            mark_used(check, obj, kind);
            add_decl_dep(check, obj);
            if !is_valid(check.store, typ) {
                return;
            }
            x.mode = Mode::Variable;
        }
        ObjKind::TypeName => x.mode = Mode::TypeExpr,
        ObjKind::Builtin(id) => {
            x.id = Some(id);
            x.mode = Mode::Builtin;
        }
        ObjKind::Func { .. } => {
            add_decl_dep(check, obj);
            generic_function(check, typ);
            x.mode = Mode::Value;
        }
        ObjKind::Nil => x.mode = Mode::Value,
        // The name of a package is refused before, and a label is
        // in no scope that a name is looked up in.
        ObjKind::PkgName { .. } | ObjKind::Label { .. } => return,
    }
    x.typ = typ;
}

/// Checks the expression `e` only to note what it refers to, and
/// answers whether it is valid: Go's `use1`. A name on the left of
/// an assignment, `lhs`, is no use of its variable.
pub fn use_expr(check: &mut Checker<'_>, e: ExprId, lhs: bool) -> bool {
    let mut x = Operand::new();
    let inner = unparen(check.tree(), e);
    if let Built::Ident(id) = kind(inner) {
        let name = ident_text(check, id);
        if name == "_" {
            return true;
        }
        let unused = lhs.then(|| unused_local(check, name)).flatten();
        expr_or_type(check, &mut x, inner, true);
        if let Some(var) = unused {
            check.used.remove(&var);
        }
    } else {
        raw_expr(check, &mut x, e, true);
    }
    x.is_valid()
}

/// The local variable that `name` stands for, if it is not used so
/// far: what Go keeps of `usedVars` to put it back after the left
/// side of an assignment is checked.
pub fn unused_local(check: &Checker<'_>, name: &str) -> Option<ObjId> {
    let var = lookup(check, name)?;
    let local = matches!(
        check.store.objects.get(var)?.kind,
        ObjKind::Var {
            kind: VarKind::Local,
            ..
        }
    );
    (local && !check.used.contains(&var)).then_some(var)
}
