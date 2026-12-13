//! A selector expression `x.f`: Go's `selector` of `call.go` and
//! `lookupError` of `errsupport.go`.

use gosyntax::ast::{Expr, ExprId, Id, Ident, SelectorExpr};
use gosyntax::token::is_exported;
use gotypes::{
    Basic, List, Lookup, Name, ObjId, ObjKind, Object, Path, PkgId, Selection, SelectionKind,
    Signature, Type, TypeId, VarKind, is_type_param, is_valid, name, names,
};
use gounicode::equal_fold;

use crate::ask::{is_interface, lookup_any_case, lookup_field_or_method, under};
use crate::builtins::under_of_plain;
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::is_complete;
use crate::decl::{decl_of, obj_decl};
use crate::expr::expr_or_type;
use crate::ident::{add_decl_dep, lookup_scope};
use crate::instances::generic_function;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span};
use crate::resolve::ident_text;

/// What the lookup of a selector found.
pub struct Found {
    /// The field, or the function that the method is.
    pub obj: ObjId,
    /// The way to it.
    pub index: Path,
    /// Whether there was a pointer on the way.
    pub indirect: bool,
}

/// Checks the selector expression `id`, which is `e`: Go's
/// `selector`. The operand comes in invalid and stays so after an
/// error, with the invalid type, which the count of the arguments of
/// a call may show (`unknown type`). The caller gives it its
/// expression. With `want_type` a type is wanted, which only a name
/// of an imported package can be.
pub fn selector(
    check: &mut Checker<'_>,
    x: &mut Operand,
    id: Id<SelectorExpr>,
    e: ExprId,
    want_type: bool,
) {
    select(check, x, (id, e), want_type);
    if !x.is_valid() {
        x.typ = Basic::Invalid.id();
    }
}

/// [`selector`] but for the type of an invalid operand.
fn select(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (id, e): (Id<SelectorExpr>, ExprId),
    want_type: bool,
) {
    let written: SelectorExpr = check.tree().get(id);
    if let Expr::Ident(name) = written.x.kind()
        && let Some(found) = lookup_scope(check, ident_text(check, name))
    {
        if let Some(imported) = imported_by(check, found.1) {
            return qualified(check, x, (written, e), (name, found.1, imported));
        }
        // Go looks the name up again as an operand. Here it is found.
        check.looked_up = Some((name, found));
    }
    expr_or_type(check, x, written.x, false);
    if x.mode == Mode::Builtin {
        let msg = format!(
            "invalid use of {} in selector expression",
            operand_text(check, x)
        );
        return fail(check, x, written.sel, Code::UncalledBuiltin, msg);
    }
    if !x.is_valid() {
        return;
    }
    // Nothing is selected of a type that is still being declared.
    if !is_complete(check, x.typ) {
        return x.invalidate();
    }
    if want_type {
        let msg = format!("{} is not a type", expr_text(check, Some(e)));
        return fail(check, x, written.sel, Code::NotAType, msg);
    }
    // A pointer is followed, so what it points to must be declared
    // too.
    let pointer = under(check.store, x.typ).map(|under| check.store.types.get(under));
    if let Some(Type::Pointer(base)) = pointer
        && !is_complete(check, base)
    {
        return x.invalidate();
    }
    let Some(found) = look_up(check, x, written.sel) else {
        return x.invalidate();
    };
    let kind = check.store.objects.get(found.obj).map(|object| object.kind);
    match kind {
        Some(ObjKind::Var { .. }) => field(check, x, (id_of(e), written), found),
        Some(ObjKind::Func { .. }) => method(check, x, (id_of(e), e), found),
        // A lookup finds a field or a method.
        Some(
            ObjKind::Const(_)
            | ObjKind::PkgName { .. }
            | ObjKind::TypeName
            | ObjKind::Label { .. }
            | ObjKind::Builtin(_)
            | ObjKind::Nil,
        )
        | None => x.invalidate(),
    }
}

/// The package that the object `obj` is the name of in a file, if it
/// is the name of an imported package.
fn imported_by(check: &Checker<'_>, obj: ObjId) -> Option<PkgId> {
    match check.store.objects.get(obj)?.kind {
        ObjKind::PkgName { imported } => Some(imported),
        ObjKind::Const(_)
        | ObjKind::Var { .. }
        | ObjKind::Func { .. }
        | ObjKind::TypeName
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => None,
    }
}

/// Makes `x` what the selector `written`, which is `e`, names in
/// the package `imported`, whose name in the file is the object
/// `pkg_name`, written as `name`: the first part of Go's `selector`.
/// A name that the package does not have is an error, but not in a
/// package that could not be imported, and one that it does not
/// export is an error and is used all the same.
fn qualified(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (written, e): (SelectorExpr, ExprId),
    (name, pkg_name, imported): (Id<Ident>, ObjId, PkgId),
) {
    if let Some(info) = check.found() {
        info.record_use(name, pkg_name);
    }
    check.used.insert(pkg_name);
    let sel = ident_text(check, written.sel);
    let store = &*check.store;
    let Some(package) = store.packages.get(imported) else {
        return;
    };
    let (scope, fake, pkg) = (package.scope, package.fake, package.name);
    let found = store.names.find(sel);
    let Some(exp) = found.and_then(|sel| store.scopes.lookup(scope, sel)) else {
        if !fake {
            let other = |have: &&str| is_exported(have) && equal_fold(have, sel);
            let have = names(store, scope).into_iter().find(other);
            let have = have.map_or_else(String::new, |have| format!(" (but have {have})"));
            let msg = format!("undefined: {}{have}", expr_text(check, Some(e)));
            let code = Code::UndeclaredImportedName;
            error(check, span(check, written.sel), code, msg);
        }
        return;
    };
    if !is_exported(sel) {
        let pkg = store.names.get(pkg);
        let msg = format!("name {sel} not exported by package {pkg}");
        error(check, span(check, written.sel), Code::UnexportedName, msg);
    }
    if let Some(info) = check.found() {
        info.record_use(written.sel, exp);
    }
    let Some(object) = check.store.objects.get(exp) else {
        return;
    };
    x.mode = match object.kind {
        ObjKind::Const(_) => Mode::Constant,
        ObjKind::TypeName => Mode::TypeExpr,
        ObjKind::Var { .. } => Mode::Variable,
        ObjKind::Func { .. } => Mode::Value,
        // A function of package `unsafe`.
        ObjKind::Builtin(id) => {
            x.id = Some(id);
            Mode::Builtin
        }
        // The scope of a package has no other kind.
        ObjKind::PkgName { .. } | ObjKind::Label { .. } | ObjKind::Nil => return,
    };
    x.typ = object.typ.unwrap_or(Basic::Invalid.id());
    generic_function(check, x.typ);
    if let Some(val) = check.store.objects.value(exp) {
        x.val = val.clone();
    }
}

/// The field or method named `name` of the type of `x`, or none with
/// the error for a name that the type has twice at one depth or not
/// at all. Go reports nothing that is missing of a type with an
/// invalid type under it.
fn look_up(check: &mut Checker<'_>, x: &Operand, name: Id<Ident>) -> Option<Found> {
    let sel = ident_text(check, name);
    let wanted = (Some(check.pkg), sel);
    let found = lookup_field_or_method(check, x.typ, x.mode == Mode::Variable, wanted);
    if let Lookup::Found {
        obj,
        index,
        indirect,
    } = found
    {
        return Some(Found {
            obj,
            index,
            indirect,
        });
    }
    let under = under(check.store, x.typ);
    if !under.is_some_and(|under| is_valid(check.store, under)) {
        return None;
    }
    let from = expr_text(check, x.expr);
    let (code, msg) = if let Lookup::Ambiguous(_) = found {
        let msg = format!("ambiguous selector {from}.{sel}");
        (Code::AmbiguousSelector, msg)
    } else if found == Lookup::NeedsPointer {
        let typ = type_text(check, x.typ);
        let msg = if x.mode == Mode::TypeExpr {
            format!("invalid method expression {typ}.{sel} (needs pointer receiver (*{typ}).{sel})")
        } else {
            format!("cannot call pointer method {sel} on {typ}")
        };
        (Code::InvalidMethodExpr, msg)
    } else {
        let why = why_missing(check, x, sel);
        let msg = format!("{from}.{sel} undefined ({why})");
        (Code::MissingFieldOrMethod, msg)
    };
    error(check, span(check, name), code, msg);
    None
}

/// The selector expression that `e` is.
pub const fn id_of(e: ExprId) -> Option<Id<SelectorExpr>> {
    if let Expr::Selector(id) = e.kind() {
        Some(id)
    } else {
        None
    }
}

/// Reports `msg` at the selected name `sel` and makes `x` invalid.
fn fail(check: &mut Checker<'_>, x: &mut Operand, sel: Id<Ident>, code: Code, msg: String) {
    error(check, span(check, sel), code, msg);
    x.invalidate();
}

/// Why the type of `x` has no field or method `sel`: Go's
/// `interfacePtrError`, or `lookupError` for what the type has under
/// the name in other letters or in another package.
fn why_missing(check: &mut Checker<'_>, x: &Operand, sel: &str) -> String {
    let typ = type_text(check, x.typ);
    let pointer = under_of_plain(check, x.typ);
    if let Some(Type::Pointer(base)) = pointer
        && is_interface(check.store, base)
    {
        let what = if is_type_param(check.store, base) {
            "type parameter"
        } else {
            "interface"
        };
        return format!("type {typ} is pointer to {what}, not {what}");
    }
    let missing = format!("type {typ} has no field or method {sel}");
    let Some((alt, how)) = alternative(check, x.typ, x.mode == Mode::Variable, sel) else {
        return missing;
    };
    let what = if matches!(alt.kind, ObjKind::Var { .. }) {
        "field"
    } else {
        "method"
    };
    let other = check.store.names.get(alt.name);
    match how {
        Alt::Misspelled => format!("{missing}, but does have {what} {other}"),
        Alt::Unexported => format!("{missing}, but does have unexported {what} {other}"),
        Alt::Inaccessible => format!("cannot refer to unexported {what} {other}"),
    }
}

/// The name `text` without its first character: Go's `tail`, which
/// gives a name of one character whole.
fn tail(text: &str) -> &str {
    let second = text.char_indices().nth(1);
    second.map_or(text, |(at, _)| text.get(at..).unwrap_or(text))
}

/// How what a type has instead of a name that was not found differs
/// from the name: the cases of Go's `lookupError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alt {
    /// In its letters.
    Misspelled,
    /// In its first letter alone, and another package does not
    /// export it.
    Unexported,
    /// In nothing: it is the name itself, of another package that
    /// does not export it.
    Inaccessible,
}

/// The field or method that the type `typ` has under the name `sel`
/// in other letters or in another package, if Go's `lookupError`
/// names it, and how it differs: always one of this package, and one
/// of another package if what is exported of the two names agrees:
/// both, or one of two that differ in the first letter alone, or
/// neither of two that are equal.
pub fn alternative(
    check: &mut Checker<'_>,
    typ: TypeId,
    addressable: bool,
    sel: &str,
) -> Option<(Object, Alt)> {
    let found = lookup_any_case(check, typ, addressable, sel);
    let Lookup::Found { obj, .. } = found else {
        return None;
    };
    let store = &*check.store;
    let alt = *store.objects.get(obj)?;
    let other = store.names.get(alt.name);
    let how = if alt.pkg == Some(check.pkg) {
        Alt::Misspelled
    } else if is_exported(sel) == is_exported(other) {
        if is_exported(sel) {
            Alt::Misspelled
        } else if sel == other {
            Alt::Inaccessible
        } else {
            return None;
        }
    } else if tail(sel) == tail(other) {
        if is_exported(sel) {
            Alt::Unexported
        } else {
            Alt::Misspelled
        }
    } else {
        return None;
    };
    Some((alt, how))
}

/// Notes what the selector expression `id` selects, and that its
/// name refers to the object: Go's `recordSelection`.
pub fn record_selection(
    check: &mut Checker<'_>,
    id: Option<Id<SelectorExpr>>,
    kind: SelectionKind,
    (recv, found): (TypeId, Found),
) {
    let Some(id) = id else {
        return;
    };
    let tree = check.tree();
    let sel = tree.get(id).sel;
    if let Some(info) = check.found() {
        info.record_use(sel, found.obj);
        let selection = Selection {
            kind,
            recv,
            obj: found.obj,
            index: found.index,
            indirect: found.indirect,
        };
        info.record_selection(tree, id, selection);
    }
}

/// Makes `x` the field that was found: a variable if `x` is one or
/// if a pointer was followed.
fn field(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (id, written): (Option<Id<SelectorExpr>>, SelectorExpr),
    found: Found,
) {
    if x.mode == Mode::TypeExpr {
        let msg = format!(
            "operand for field selector {} must be value of type {}",
            ident_text(check, written.sel),
            type_text(check, x.typ)
        );
        error(
            check,
            span(check, written.x),
            Code::MissingFieldOrMethod,
            msg,
        );
        return x.invalidate();
    }
    let typ = check.store.objects.get(found.obj).and_then(|obj| obj.typ);
    x.mode = if x.mode == Mode::Variable || found.indirect {
        Mode::Variable
    } else {
        Mode::Value
    };
    let recv = x.typ;
    x.typ = typ.unwrap_or(Basic::Invalid.id());
    record_selection(check, id, SelectionKind::FieldVal, (recv, found));
}

/// Makes `x` the method that was found: of a type a function that
/// takes the receiver first, of a value the function without its
/// receiver.
///
/// A declared method is checked first. One that is being checked has
/// the empty signature, without a receiver, as in Go.
fn method(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (id, e): (Option<Id<SelectorExpr>>, ExprId),
    found: Found,
) {
    if let Some(decl) = decl_of(check, found.obj) {
        obj_decl(check, decl);
    }
    add_decl_dep(check, found.obj);
    let typ = check.store.objects.get(found.obj).and_then(|obj| obj.typ);
    let signature = typ.map(|typ| check.store.types.get(typ));
    let Some(Type::Signature(at)) = signature else {
        return x.invalidate();
    };
    let signature = check.store.types.signature(at);
    let recv = x.typ;
    let typ = if x.mode == Mode::TypeExpr {
        record_selection(check, id, SelectionKind::MethodExpr, (recv, found));
        let Some(typ) = method_expr(check, signature, recv) else {
            let msg = "illegal cycle in method declaration".to_owned();
            error(check, span(check, e), Code::InvalidDeclCycle, msg);
            return x.invalidate();
        };
        typ
    } else {
        record_selection(check, id, SelectionKind::MethodVal, (recv, found));
        check.store.types.push_signature(Signature {
            recv: None,
            ..signature
        })
    };
    x.mode = Mode::Value;
    x.typ = typ;
}

/// The type of a method expression: the function type `signature`
/// of the method with a first parameter of the type `recv`. If the
/// next parameter has a name, the first has the receiver's, or `_`,
/// so that a message shows names for all or for none. None for a
/// method without a receiver, which is still being checked.
fn method_expr(check: &mut Checker<'_>, signature: Signature, recv: TypeId) -> Option<TypeId> {
    let store = &mut *check.store;
    let old = store.objects.get(signature.recv?)?;
    let (pos, pkg, own) = (old.pos, old.pkg, old.name);
    let mut params = vec![signature.recv?];
    params.extend_from_slice(store.types.vars(signature.params));
    let first = params.get(1).map(|&param| name(store, param));
    let named = match first {
        Some(first) if !first.is_empty() && own != Name::EMPTY => own,
        Some(first) if !first.is_empty() => Name::BLANK,
        Some(_) | None => Name::EMPTY,
    };
    let param = Object::var(VarKind::Param, pos, pkg, named).of(Some(recv));
    let param = store.objects.push(param);
    if let Some(first) = params.first_mut() {
        *first = param;
    }
    let params = store.types.tuple(&params);
    Some(store.types.push_signature(Signature {
        recv: None,
        params,
        results: signature.results,
        tparams: signature.tparams,
        rparams: List::EMPTY,
        scope: None,
        variadic: signature.variadic,
    }))
}
