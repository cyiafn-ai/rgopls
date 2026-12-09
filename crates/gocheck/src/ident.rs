//! Names and types as written: Go's `ident`, `typ`, `varType` and
//! `typInternal` of `typexpr.go`.

use gosyntax::ast::{ExprId, Id, Ident, Pos, StarExpr, unparen};
use gotypes::{Basic, ObjId, ObjKind, Type, TypeId, VarKind, is_valid, lookup_parent};

use crate::built::{Built, Unchecked, kind};
use crate::checker::{Checker, Delayed};
use crate::code::Code;
use crate::decl::{decl_of, obj_decl, type_of};
use crate::deep::nested;
use crate::expr::{expr_or_type, raw_expr};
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
        ObjKind::Builtin(_) => "built-in function",
        ObjKind::Nil => "untyped nil",
        ObjKind::PkgName { .. }
        | ObjKind::TypeName
        | ObjKind::Func { .. }
        | ObjKind::Label { .. } => "",
    }
}

/// The object that the name `name` stands for where the checker
/// is: Go's `lookupScope`.
fn lookup(check: &Checker<'_>, name: &str) -> Option<ObjId> {
    let name = check.store.names.find(name)?;
    lookup_parent(check.store, check.env.scope, name, Pos::NONE).map(|(_, obj)| obj)
}

/// Notes that the value being declared refers to the object
/// `to` of the package scope: Go's `addDeclDep`.
fn add_decl_dep(check: &mut Checker<'_>, to: ObjId) {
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

/// Checks the identifier `id` as an operand, or as a type with
/// `want_type`: Go's `ident`. The operand comes in invalid and the
/// caller gives it its expression.
pub fn ident(check: &mut Checker<'_>, x: &mut Operand, id: Id<Ident>, want_type: bool) {
    let name = ident_text(check, id);
    let Some(obj) = lookup(check, name) else {
        // The parser gives no name that Go would not call one.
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
            &format!("predeclared {name}"),
        )
    {
        return;
    }
    if let Some(info) = check.found() {
        info.record_use(id, obj);
    }
    let Some(kind) = check.store.objects.get(obj).map(|object| object.kind) else {
        return;
    };
    if want_type && kind != ObjKind::TypeName {
        let msg = format!("{name} ({}) is not a type", object_kind(kind));
        error(check, span(check, id), Code::NotAType, msg);
        return;
    }
    if type_of(check, obj).is_none()
        && let Some(decl) = decl_of(check, obj)
    {
        obj_decl(check, decl);
    }
    let typ = type_of(check, obj).unwrap_or(Basic::Invalid.id());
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
        ObjKind::Nil => x.mode = Mode::Value,
        // No declaration that is built makes one of these.
        ObjKind::PkgName { .. } | ObjKind::Func { .. } | ObjKind::Label { .. } => return,
    }
    x.typ = typ;
}

/// The type that the expression `e` is: Go's `typ`, which is
/// `declaredType` without a name.
pub fn type_expr(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let mut typ = Basic::Invalid.id();
    nested(check, |checker| typ = typ_internal(checker, e));
    if let Some(info) = check.found() {
        info.record(e, Mode::TypeExpr, typ, None);
    }
    typ
}

/// The type of a variable that the expression `e` is: Go's
/// `varType`.
pub fn var_type(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let typ = type_expr(check, e);
    valid_var_type(check, e, typ);
    typ
}

/// Checks later that `typ`, written as `e`, can be the type of a
/// variable: Go's `validVarType`.
pub fn valid_var_type(check: &mut Checker<'_>, e: ExprId, typ: TypeId) {
    let file = check.env.file;
    check.delayed.push(Delayed::VarType { file, expr: e, typ });
}

/// The type that the expression `e` is, and the invalid type for
/// what is none: Go's `typInternal`. The parser puts no literal, no
/// operator and no call where a type is written, so Go's error for
/// them is not built.
fn typ_internal(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    match kind(e) {
        Built::Bad => {}
        Built::Ident(id) => {
            let mut x = Operand::new();
            ident(check, &mut x, id, true);
            if x.mode == Mode::TypeExpr {
                return x.typ;
            }
        }
        Built::Paren(paren) => return type_expr(check, check.tree().get(paren).x),
        Built::Star(star) => {
            let star: StarExpr = check.tree().get(star);
            let base = var_type(check, star.x);
            if is_valid(check.store, base) {
                return check.store.types.push(Type::Pointer(base));
            }
        }
        Built::BasicLit(_) | Built::Unary(_) | Built::Binary(_) | Built::Call(_) | Built::Other => {
            check.decline(Unchecked::Syntax);
        }
    }
    Basic::Invalid.id()
}

/// Checks the expression `e` only to note what it refers to:
/// Go's `use1`.
pub fn use_expr(check: &mut Checker<'_>, e: ExprId) {
    let mut x = Operand::new();
    let inner = unparen(check.tree(), e);
    if let Built::Ident(id) = kind(inner) {
        if ident_text(check, id) != "_" {
            expr_or_type(check, &mut x, inner);
        }
    } else {
        raw_expr(check, &mut x, e);
    }
}
