//! A selector expression `x.f`: Go's `selector` of `call.go` and
//! `lookupError` of `errsupport.go`.

use gosyntax::ast::{Expr, ExprId, Id, Ident, SelectorExpr};
use gosyntax::token::is_exported;
use gotypes::{
    Basic, List, Lookup, Name, ObjId, ObjKind, Object, Path, Selection, SelectionKind, Signature,
    Type, TypeId, VarKind, is_interface, is_valid, lookup_any_case, lookup_field_or_method, name,
    under,
};

use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::is_complete;
use crate::decl::{decl_of, obj_decl};
use crate::expr::expr_or_type;
use crate::ident::add_decl_dep;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span};
use crate::resolve::ident_text;

/// What the lookup of a selector found.
struct Found {
    /// The field, or the function that the method is.
    obj: ObjId,
    /// The way to it.
    index: Path,
    /// Whether there was a pointer on the way.
    indirect: bool,
}

/// Checks the selector expression `id`, which is `e`: Go's
/// `selector`. The operand comes in invalid and stays so after an
/// error, with the invalid type, which the count of the arguments of
/// a call may show (`unknown type`). The caller gives it its
/// expression. With `want_type` a type is wanted, which no selector
/// is while no package is imported.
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
    expr_or_type(check, x, written.x);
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

/// The field or method named `name` of the type of `x`, or none with
/// the error for a name that the type has twice at one depth or not
/// at all. Go reports nothing that is missing of a type with an
/// invalid type under it.
fn look_up(check: &mut Checker<'_>, x: &Operand, name: Id<Ident>) -> Option<Found> {
    let sel = ident_text(check, name);
    let wanted = (Some(check.pkg), sel);
    let found = lookup_field_or_method(check.store, x.typ, x.mode == Mode::Variable, wanted);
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
const fn id_of(e: ExprId) -> Option<Id<SelectorExpr>> {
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
/// the name in other letters.
///
/// Only the universe has a method of another package, the exported
/// `Error`, so Go's words for a name that another package does not
/// export are not built.
fn why_missing(check: &Checker<'_>, x: &Operand, sel: &str) -> String {
    let store = &*check.store;
    let typ = type_text(check, x.typ);
    let pointer = under(store, x.typ).map(|under| store.types.get(under));
    if let Some(Type::Pointer(base)) = pointer
        && is_interface(store, base)
    {
        return format!("type {typ} is pointer to interface, not interface");
    }
    let missing = format!("type {typ} has no field or method {sel}");
    let Some(alt) = misspelled(check, x.typ, x.mode == Mode::Variable, sel) else {
        return missing;
    };
    let what = if matches!(alt.kind, ObjKind::Var { .. }) {
        "field"
    } else {
        "method"
    };
    let other = store.names.get(alt.name);
    format!("{missing}, but does have {what} {other}")
}

/// The field or method that the type `typ` has under the name `sel`
/// in other letters, if Go's `lookupError` names it: always one of
/// this package, and the `Error` of the universe only if the name
/// asked is exported or differs in its first letter alone.
pub fn misspelled<'c>(
    check: &'c Checker<'_>,
    typ: TypeId,
    addressable: bool,
    sel: &str,
) -> Option<&'c Object> {
    let store = &*check.store;
    let Lookup::Found { obj, .. } = lookup_any_case(store, typ, addressable, sel) else {
        return None;
    };
    let alt = store.objects.get(obj)?;
    let other = store.names.get(alt.name);
    let tail = |text: &str| text.chars().skip(1).collect::<String>();
    let named = alt.pkg == Some(check.pkg)
        || (is_exported(other) && (is_exported(sel) || tail(sel) == tail(other)));
    named.then_some(alt)
}

/// Notes what the selector expression `id` selects, and that its
/// name refers to the object: Go's `recordSelection`.
fn record(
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
    record(check, id, SelectionKind::FieldVal, (recv, found));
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
        record(check, id, SelectionKind::MethodExpr, (recv, found));
        let Some(typ) = method_expr(check, signature, recv) else {
            let msg = "illegal cycle in method declaration".to_owned();
            error(check, span(check, e), Code::InvalidDeclCycle, msg);
            return x.invalidate();
        };
        typ
    } else {
        record(check, id, SelectionKind::MethodVal, (recv, found));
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
