//! Checking the declarations of the package scope: Go's
//! `packageObjects`, `objDecl`, `constDecl` and `varDecl`, and the
//! checks that wait for them.

use goconstant::make_int64;
use gosyntax::ast::ExprId;
use gotypes::{Basic, Info, ObjId, Type, TypeId, is_basic, is_valid, type_set, under};

use crate::assign::{init_const, init_var, init_vars};
use crate::checker::{Checker, Declares, Delayed};
use crate::code::Code;
use crate::expr::expr;
use crate::ident::{type_expr, var_type};
use crate::operand::{Operand, type_text};
use crate::report::{error, soft_error, span};

/// Checks every object of the package scope, in the order of the
/// source: Go's `packageObjects`.
pub fn package_objects(check: &mut Checker<'_>) {
    for decl in 0..check.decls.len() {
        obj_decl(check, decl);
    }
}

/// The number of the declaration of `obj`, if the package scope
/// declares it: Go's `objMap`.
pub fn decl_of(check: &Checker<'_>, obj: ObjId) -> Option<usize> {
    let object = check.store.objects.get(obj)?;
    let at = usize::try_from(object.order.checked_sub(1)?).ok()?;
    let decl = check.decls.get(at)?;
    (decl.obj == obj).then_some(at)
}

/// Gives the object `obj` the type `typ`.
pub fn set_type(check: &mut Checker<'_>, obj: ObjId, typ: TypeId) {
    if let Some(object) = check.store.objects.get_mut(obj) {
        object.typ = Some(typ);
    }
}

/// The type of the object `obj`, once it has one.
pub fn type_of(check: &Checker<'_>, obj: ObjId) -> Option<TypeId> {
    check.store.objects.get(obj)?.typ
}

/// Checks the declaration `at` unless it is checked already:
/// Go's `objDecl`.
///
/// A constant or a variable that is reached again while it is being
/// checked refers to itself. Go finds a cycle of them valid here and
/// reports it with the initialization order, so one that has no type
/// yet only gets the invalid type.
pub fn obj_decl(check: &mut Checker<'_>, at: usize) {
    let Some(decl) = check.decls.get(at) else {
        return;
    };
    let (obj, file, what, grey) = (decl.obj, decl.file, decl.what, decl.on_path);
    let (typ, init) = (decl.typ, decl.init);
    if type_of(check, obj).is_some() {
        return;
    }
    if grey {
        set_type(check, obj, Basic::Invalid.id());
        return;
    }
    if let Some(decl) = check.decls.get_mut(at) {
        decl.on_path = true;
    }
    let outer = check.env.clone();
    check.enter(file);
    check.env.decl = Some(at);
    match what {
        Declares::Const { inherited, iota } => {
            check.env.iota = Some(make_int64(i64::from(iota)));
            const_decl(check, obj, typ, (init, inherited));
        }
        Declares::Var(_) => {
            let group = Checker::group_of(what);
            let owner = group.and_then(|group| check.groups.get(group)?.owner);
            check.env.decl = owner.or(Some(at));
            var_decl(check, obj, typ, (init, group));
        }
    }
    check.env = outer;
}

/// Checks the variable `obj` with the type `typ` and the value
/// `init`, both as written: Go's `varDecl`. A variable of the group
/// `group` shares the value with the others of it.
fn var_decl(
    check: &mut Checker<'_>,
    obj: ObjId,
    typ: Option<ExprId>,
    (init, group): (Option<ExprId>, Option<usize>),
) {
    let declared = typ.map(|written| {
        let typ = var_type(check, written);
        set_type(check, obj, typ);
        typ
    });
    let Some(init) = init else {
        if declared.is_none() {
            set_type(check, obj, Basic::Invalid.id());
        }
        return;
    };
    let lhs = group.and_then(|group| check.groups.get(group));
    let Some(lhs) = lhs.map(|group| group.lhs.clone()) else {
        let mut x = Operand::new();
        expr(check, &mut x, init);
        init_var(check, obj, &mut x, "variable declaration");
        return;
    };
    if let Some(typ) = declared {
        for &other in &lhs {
            set_type(check, other, typ);
        }
    }
    init_vars(check, &lhs, init);
}

/// Checks the constant `obj` with the type `typ` and the value
/// `init`, both as written: Go's `constDecl`.
///
/// The errors in a value that the constant inherits are reported
/// at the constant.
fn const_decl(
    check: &mut Checker<'_>,
    obj: ObjId,
    typ: Option<ExprId>,
    (init, inherited): (Option<ExprId>, bool),
) {
    if let Some(written) = typ {
        let typ = type_expr(check, written);
        if !is_basic(check.store, typ, Info::CONST_TYPE) {
            if under(check.store, typ).is_some_and(|under| is_valid(check.store, under)) {
                let msg = format!("invalid constant type {}", type_text(check, typ));
                error(check, span(check, written), Code::InvalidConstType, msg);
            }
            set_type(check, obj, Basic::Invalid.id());
            return;
        }
        set_type(check, obj, typ);
    }
    let mut x = Operand::new();
    if let Some(init) = init {
        if inherited {
            check.env.errpos = check.store.objects.get(obj).map(|object| object.pos);
        }
        expr(check, &mut x, init);
    }
    init_const(check, obj, &mut x);
}

/// Runs the checks that waited for the declarations: Go's
/// `processDelayed`.
pub fn process_delayed(check: &mut Checker<'_>) {
    let mut next = 0;
    while let Some(&action) = check.delayed.get(next) {
        next += 1;
        match action {
            Delayed::VarType { file, expr, typ } => {
                check.enter(file);
                check_var_type(check, expr, typ);
            }
        }
    }
}

/// Reports an interface that only a constraint can be where it is
/// the type of a variable: what Go's `validVarType` does later.
/// `comparable` is the one such interface of constant declarations.
fn check_var_type(check: &mut Checker<'_>, expr: ExprId, typ: TypeId) {
    let Some(under) = under(check.store, typ) else {
        return;
    };
    let Type::Interface(_) = check.store.types.get(under) else {
        return;
    };
    let Some(set) = type_set(check.store, under) else {
        return;
    };
    if set.is_method_set() {
        return;
    }
    let msg = format!(
        "cannot use type {} outside a type constraint: interface is (or embeds) comparable",
        type_text(check, typ)
    );
    soft_error(
        check,
        span(check, expr),
        Code::MisplacedConstraintIface,
        msg,
    );
}
