//! Checking the declarations of the package scope: Go's
//! `packageObjects`, `objDecl`, `constDecl`, `varDecl`, `typeDecl` and
//! `cleanup`.

use goconstant::make_int64;
use gosyntax::ast::{ExprId, Field, FieldList, Id, TypeSpec};
use gotypes::{
    Basic, Info, ObjId, Type, TypeId, as_named, declare_alias, declare_named, is_basic,
    is_type_param, is_valid, set_rhs, settle_bound, settle_declared, settled, type_params,
    type_set, under,
};

use crate::assign::{init_const, init_var, new_target};
use crate::assignments::init_vars;
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::{rhs_of, valid_cycle, valid_type};
use crate::declinfo::{Decl, Declares};
use crate::delayed::{Delayed, later};
use crate::expr::expr;
use crate::funcs::{collect_methods, func_decl};
use crate::operand::{Operand, type_text};
use crate::report::{at, error, span};
use crate::tparams::{collect_type_params, open_scope};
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
            if matches!(what, Some(Declares::Type { alias: is, .. }) if is == alias) {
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
        Declares::Type { spec, .. } => {
            check.env.decl = None;
            if typ.is_some() {
                type_decl(check, obj, spec);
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

/// The first field of the type parameters `list` of a declaration:
/// Go's `tparam0`.
fn first_param(check: &Checker<'_>, list: Option<Id<FieldList>>) -> Option<Id<Field>> {
    let fields = check.tree().get(list?).list;
    (!fields.is_empty()).then(|| fields.id(0))
}

/// Whether the Go version of the file has what the declaration
/// `spec` needs, with Go's error if not: one error at most, for the
/// newest version asked first.
fn spec_version(check: &mut Checker<'_>, spec: TypeSpec) -> bool {
    let first = first_param(check, spec.type_params);
    let alias = spec.assign.is_valid();
    if first.is_none() && !alias {
        return true;
    }
    let wanted = [
        first.map(|first| {
            let (since, what) = if alias {
                (Since::Go1_23, "generic type alias")
            } else {
                (Since::Go1_18, "type parameter")
            };
            (span(check, first), since, what)
        }),
        alias.then(|| (at(check, spec.assign), Since::Go1_9, "type alias")),
    ];
    for (place, since, what) in wanted.into_iter().flatten() {
        if !check.env.lang.allows(since) {
            check.version_error(place, since, what);
            return false;
        }
    }
    true
}

/// Checks the declaration of the type name `obj` by the spec `id`:
/// Go's `typeDecl`.
///
/// The name has its type before the right-hand side is read, so that
/// the type can be inside itself. That it is not inside itself in a
/// way no value could be is checked when all declarations are done.
/// The type parameters are declared in a scope of their own, which
/// reaches over the spec.
pub fn type_decl(check: &mut Checker<'_>, obj: ObjId, id: Id<TypeSpec>) {
    let spec: TypeSpec = check.tree().get(id);
    let file = check.env.file;
    let rhs = spec_version(check, spec).then_some(spec.ty);
    later(check, Delayed::ValidType { obj, file, rhs });
    let alias = spec.assign.is_valid();
    let typ = if alias {
        declare_alias(check.store, obj)
    } else {
        declare_named(check.store, obj)
    };
    check.declared.push(typ);
    let outer = check.env.scope;
    if let Some(list) = spec.type_params {
        open_scope(check, id);
        collect_type_params(check, typ, list);
    }
    let rhs = defined_type(check, spec.ty, obj);
    set_rhs(check.store, typ, rhs);
    let misplaced = if alias {
        let own = type_params(check.store, typ);
        let own = own.of(&check.store.types.pools().types);
        own.contains(&rhs)
            .then_some("cannot use type parameter declared in alias declaration as RHS")
    } else {
        is_type_param(check.store, rhs)
            .then_some("cannot use a type parameter as RHS in type declaration")
    };
    if let Some(msg) = misplaced {
        let code = Code::MisplacedTypeParam;
        error(check, span(check, spec.ty), code, msg.to_owned());
        set_rhs(check.store, typ, Basic::Invalid.id());
    }
    check.env.scope = outer;
}

/// Reports the type that `obj` declares in `file` if a value of it
/// would hold a value of itself, and a constraint of another package
/// that it is declared as before go1.18, which is written as
/// `written`: what Go's `typeDecl` does later. A declaration with a
/// version error of its own has no `written`.
///
/// Only the version needs the file, so it is entered only for a type
/// of another package.
pub fn valid_type_decl(check: &mut Checker<'_>, obj: ObjId, file: usize, written: Option<ExprId>) {
    valid_type(check, obj);
    let rhs = type_of(check, obj).and_then(|typ| rhs_of(check.store, typ));
    let Some((rhs, written)) = rhs.zip(written) else {
        return;
    };
    if !is_imported(check, rhs) {
        return;
    }
    check.enter(file);
    let constraint = settled(check.store, |store| {
        let set = under(store, rhs).and_then(|under| type_set(store, under));
        set.is_some_and(|set| !set.is_method_set())
    });
    if constraint {
        let what = format!("using type constraint {}", type_text(check, rhs));
        check.verify_version(span(check, written), Since::Go1_18, &what);
    }
}

/// Whether `typ` is a defined type of another package: the first
/// half of Go's `isImportedConstraint`, whose second half is that
/// only a constraint can be the type.
fn is_imported(check: &Checker<'_>, typ: TypeId) -> bool {
    let Some(named) = as_named(check.store, typ) else {
        return false;
    };
    let named = check.store.types.named(named);
    let obj = named.and_then(|named| check.store.objects.get(named.obj));
    let pkg = obj.and_then(|obj| obj.pkg);
    pkg.is_some_and(|pkg| pkg != check.pkg)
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
    for at in 0..check.declared.len() {
        let Some(&typ) = check.declared.get(at) else {
            break;
        };
        if matches!(check.store.types.get(typ), Type::TypeParam(_)) {
            settle_bound(check.store, typ);
        } else {
            settle_declared(check.store, typ);
        }
    }
}
