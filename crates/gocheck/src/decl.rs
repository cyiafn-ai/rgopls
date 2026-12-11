//! Checking the declarations of the package scope: Go's
//! `packageObjects`, `objDecl`, `constDecl`, `varDecl`, `typeDecl` and
//! `cleanup`.

use goconstant::make_int64;
use gosyntax::ast::{ExprId, Pos};
use gotypes::{
    Basic, Info, ObjId, TypeId, declare_alias, declare_named, is_basic, is_valid, set_rhs,
    settle_declared, under,
};

use crate::assign::{init_const, init_var, new_target};
use crate::assignments::init_vars;
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::valid_cycle;
use crate::declinfo::{Decl, Declares};
use crate::delayed::{Delayed, later};
use crate::expr::expr;
use crate::funcs::{collect_methods, func_decl};
use crate::operand::{Operand, type_text};
use crate::report::{at, error, span};
use crate::typesets::{resume, settle};
use crate::typexpr::{defined_type, type_expr, var_type};
use crate::version::Since;

/// Checks every object of the package scope: Go's `packageObjects`.
///
/// The types that are no aliases come first, then the aliases, then
/// everything else, each in the order of the source. Go checks them
/// so because an alias must know what it stands for before a value
/// asks.
pub fn package_objects(check: &mut Checker<'_>) {
    // A type that `direct_cycles` made invalid is never checked, but
    // its methods are still compared with each other.
    for at in 0..check.type_decls.len() {
        let decl = check.type_decls.get(at).map(|&decl| decl_at(check, decl));
        let obj = decl.flatten().map(|decl| decl.obj);
        if let Some(obj) = obj.filter(|&obj| type_of(check, obj).is_some()) {
            collect_methods(check, obj);
        }
    }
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

/// The declaration numbered `at`.
fn decl_at<'c>(check: &'c Checker<'_>, at: u32) -> Option<&'c Decl> {
    check.decls.get(usize::try_from(at).ok()?)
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
        // A function keeps the empty signature it has while it is
        // checked, whatever the cycle is.
        let (value, func) = (!decl.is_type(), decl.is_func());
        if (!valid_cycle(check, at) || value) && !func {
            set_type(check, obj, Basic::Invalid.id());
        }
        return;
    }
    if type_of(check, obj).is_some() {
        return;
    }
    on_path(check, at, true);
    let outer = check.env.clone();
    settle(check);
    check.enter(file);
    check.env.decl = Some(at);
    match what {
        Declares::Const { inherited, iota } => {
            check.env.iota = Some(make_int64(i64::from(iota)));
            const_decl(check, obj, typ, (init, inherited));
        }
        Declares::Var(_) => {
            let group = Checker::group_of(what).and_then(|group| check.groups.get(group));
            check.env.decl = group.and_then(|group| group.owner).or(Some(at));
            let lhs = group.map(|group| group.lhs.clone());
            var_decl(check, obj, typ, init, lhs.as_deref());
        }
        Declares::Type(assign) => {
            check.env.decl = None;
            if let Some(rhs) = typ {
                type_decl(check, obj, rhs, assign);
                collect_methods(check, obj);
            }
        }
        Declares::Func(id) => {
            check.env.decl = None;
            func_decl(check, obj, id);
        }
    }
    resume(check, outer);
    on_path(check, at, false);
}

/// Puts the declaration `at` on the path of the declarations that are
/// being checked, or takes it off as the last one: Go's `push` and
/// `pop`.
pub fn on_path(check: &mut Checker<'_>, at: usize, on: bool) {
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
pub fn type_decl(check: &mut Checker<'_>, obj: ObjId, rhs: ExprId, assign: Pos) {
    later(check, Delayed::ValidType(obj));
    let typ = if assign.is_valid() {
        check.verify_version(at(check, assign), Since::Go1_9, "type alias");
        declare_alias(check.store, obj)
    } else {
        declare_named(check.store, obj)
    };
    check.declared.push(typ);
    let rhs = defined_type(check, rhs, obj);
    set_rhs(check.store, typ, rhs);
}

/// Checks the variable `obj` with the type `typ` and the value
/// `init`, both as written: Go's `varDecl`. The variables `lhs`, of
/// which `obj` is one, share the value.
pub fn var_decl(
    check: &mut Checker<'_>,
    obj: ObjId,
    typ: Option<ExprId>,
    init: Option<ExprId>,
    lhs: Option<&[ObjId]>,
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
    let Some(lhs) = lhs.filter(|lhs| lhs.len() > 1) else {
        if let Some(typ) = declared {
            new_target(check, typ);
        }
        let mut x = Operand::new();
        expr(check, &mut x, init);
        init_var(check, obj, &mut x, "variable declaration");
        return;
    };
    if let Some(typ) = declared {
        for &other in lhs {
            set_type(check, other, typ);
        }
    }
    init_vars(check, lhs, &[init], None);
}

/// Checks the constant `obj` with the type `typ` and the value
/// `init`, both as written: Go's `constDecl`.
///
/// The errors in a value that the constant inherits are reported
/// at the constant.
pub fn const_decl(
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

/// Finds what every type of the declarations stands for, which the
/// declarations left open until it was asked: Go's `cleanup`.
pub fn cleanup(check: &mut Checker<'_>) {
    for &typ in &check.declared {
        settle_declared(check.store, typ);
    }
}
