//! Checking the declarations of the package scope: Go's
//! `packageObjects`, `objDecl`, `constDecl`, `varDecl` and `typeDecl`,
//! and the checks that wait for them.

use goconstant::make_int64;
use gosyntax::ast::{ExprId, Pos};
use gotypes::{
    Basic, Info, ObjId, Type, TypeId, comparable, declare_alias, declare_named, is_basic, is_valid,
    set_rhs, settle_declared, type_set, under,
};

use crate::assign::{init_const, init_var, init_vars, new_target};
use crate::checker::{Checker, Declares, Delayed};
use crate::code::Code;
use crate::cycles::{valid_cycle, valid_type};
use crate::expr::expr;
use crate::operand::{Operand, type_text};
use crate::report::{at, error, soft_error, span};
use crate::typexpr::{type_expr, var_type};
use crate::version::Since;

/// Checks every object of the package scope: Go's `packageObjects`.
///
/// The types that are no aliases come first, then the aliases, then
/// everything else, each in the order of the source. Go checks them
/// so because an alias must know what it stands for before a value
/// asks.
pub fn package_objects(check: &mut Checker<'_>) {
    for alias in [false, true] {
        for at in 0..check.type_decls.len() {
            let Some(&decl) = check.type_decls.get(at) else {
                break;
            };
            let decl = usize::try_from(decl).unwrap_or(usize::MAX);
            let what = check.decls.get(decl).map(|decl| decl.what);
            if matches!(what, Some(Declares::Type(assign)) if assign.is_valid() == alias) {
                obj_decl(check, decl);
            }
        }
    }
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
/// A declaration that is reached again while it is being checked
/// refers to itself. A cycle of constants and variables is valid here
/// and reported with the initialization order, so one of them that
/// has no type yet only gets the invalid type. A cycle of types is
/// valid when a type definition is on it. Any other cycle is reported
/// and its object gets the invalid type.
pub fn obj_decl(check: &mut Checker<'_>, at: usize) {
    let Some(decl) = check.decls.get(at) else {
        return;
    };
    let (obj, file, what, grey) = (decl.obj, decl.file, decl.what, decl.on_path);
    let (typ, init) = (decl.typ, decl.init);
    if grey {
        // A constant or a variable is asked only while it has no type
        // (`ident`), so it has none here, which is Go's other reason.
        let value = !decl.is_type();
        if !valid_cycle(check, at) || value {
            set_type(check, obj, Basic::Invalid.id());
        }
        return;
    }
    if type_of(check, obj).is_some() {
        return;
    }
    on_path(check, at, true);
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
        Declares::Type(assign) => {
            check.env.decl = None;
            if let Some(rhs) = typ {
                type_decl(check, obj, rhs, assign);
            }
        }
    }
    check.env = outer;
    on_path(check, at, false);
}

/// Puts the declaration `at` on the path of the declarations that are
/// being checked, or takes it off as the last one: Go's `push` and
/// `pop`.
fn on_path(check: &mut Checker<'_>, at: usize, on: bool) {
    if let Some(decl) = check.decls.get_mut(at) {
        decl.on_path = on;
    }
    if on {
        check.path.push(u32::try_from(at).unwrap_or(u32::MAX));
    } else {
        check.path.pop();
    }
}

/// Checks the declaration of the type name `obj` with the type `rhs`
/// as written, an alias when `assign` is the place of a `=`: Go's
/// `typeDecl`.
///
/// The name has its type before the right-hand side is read, so that
/// the type can be inside itself. That it is not inside itself in a
/// way no value could be is checked when all declarations are done.
fn type_decl(check: &mut Checker<'_>, obj: ObjId, rhs: ExprId, assign: Pos) {
    check.delayed.push(Delayed::ValidType(obj));
    let typ = if assign.is_valid() {
        check.verify_version(at(check, assign), Since::Go1_9, "type alias");
        declare_alias(check.store, obj)
    } else {
        declare_named(check.store, obj)
    };
    check.declared.push(typ);
    let rhs = type_expr(check, rhs);
    set_rhs(check.store, typ, rhs);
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
        if let Some(typ) = declared {
            new_target(check, typ);
        }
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
            Delayed::ValidType(obj) => valid_type(check, obj),
            Delayed::MapKey { file, expr, key } => {
                check.enter(file);
                if !comparable(check.store, key) {
                    let msg = format!("invalid map key type {}", type_text(check, key));
                    error(check, span(check, expr), Code::IncomparableMapKey, msg);
                }
            }
        }
    }
}

/// Finds what every type of the declarations stands for, which the
/// declarations left open until it was asked: Go's `cleanup`.
pub fn cleanup(check: &mut Checker<'_>) {
    for &typ in &check.declared {
        settle_declared(check.store, typ);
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
