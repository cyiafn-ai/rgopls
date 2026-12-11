//! Assigning a value to a type: Go's `assignableTo` of `operand.go`
//! and `assignment`, `initConst`, `initVar` and `initVars` of
//! `assignments.go`.

use gosyntax::ast::{ExprId, unparen};
use gotypes::{
    Basic, ChanDir, ObjId, Object, Store, Type, TypeId, VarKind, default_type, has_name, identical,
    is_interface, is_typed, is_valid, resolve_under, unalias, under, unmet, unmet_cause,
};

use crate::arguments::multi_expr;
use crate::binary::is_plain_interface;
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
use crate::funcs::{Asker, declare_wanted};
use crate::operand::{Operand, StandIn, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of};
use crate::untyped::{implicit, take};

/// Whether the underlying type `under` is a pointer to an
/// interface: Go's `isInterfacePtr`.
fn is_interface_ptr(check: &Checker<'_>, under: TypeId) -> bool {
    let Type::Pointer(base) = check.store.types.get(under) else {
        return false;
    };
    is_interface(check.store, base)
}

/// Why an operand cannot be assigned to a type.
#[derive(Debug)]
pub struct Unassignable {
    /// Go's code for the error.
    pub code: Code,
    /// What the message of the error adds, or nothing.
    pub cause: String,
}

impl Unassignable {
    /// A refusal with Go's usual code and the cause `cause`.
    const fn because(cause: String) -> Self {
        Self {
            code: Code::IncompatibleAssign,
            cause,
        }
    }
}

/// Whether the valid operand `x` can be assigned to a variable of
/// the type `target`: Go's `assignableTo`. Anything can be assigned
/// to an invalid type, which an alias can stand for, so that its
/// error stays the only one. A refusal has a cause only with
/// `explain`.
pub fn assignable_to(
    check: &mut Checker<'_>,
    x: &Operand,
    target: TypeId,
    explain: bool,
) -> Result<(), Unassignable> {
    let store = &*check.store;
    let (v, t) = (unalias(store, x.typ), unalias(store, target));
    if !is_valid(store, t) || identical(store, v, t) {
        return Ok(());
    }
    let no = Err(Unassignable::because(String::new()));
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return no;
    };
    if !is_typed(store, vu) {
        return implicit(check, x, t).map_or(no, |_| Ok(()));
    }
    // Go compares the two before it asks for their names, and the
    // comparison of two interfaces computes their type sets.
    let unnamed = !has_name(store, v) || !has_name(store, t);
    if identical(store, vu, tu) && unnamed {
        return Ok(());
    }
    let interface = |store: &Store, typ| matches!(store.types.get(typ), Type::Interface(_));
    if interface(store, tu) || is_interface_ptr(check, tu) {
        declare_wanted(check, (v, t), Asker::Implements { cause: explain });
        let store = &*check.store;
        let Some(lacking) = unmet(store, v, t, false) else {
            return Ok(());
        };
        let cause = explain
            .then(|| unmet_cause(store, (v, t), &lacking, false, check.qualifier()))
            .flatten();
        return Err(Unassignable {
            code: Code::InvalidIfaceAssign,
            cause: cause.unwrap_or_default(),
        });
    }
    if interface(store, vu) {
        declare_wanted(check, (t, v), Asker::Implements { cause: false });
        if unmet(check.store, t, v, false).is_none() {
            return Err(Unassignable::because("need type assertion".to_owned()));
        }
    }
    let store = &*check.store;
    // A channel that sends and receives can become one that does
    // less, unless both types have names.
    if let (Type::Chan(from), Type::Chan(to)) = (store.types.get(vu), store.types.get(tu))
        && from.dir == ChanDir::SendRecv
        && identical(store, from.elem, to.elem)
    {
        return if unnamed {
            Ok(())
        } else {
            Err(Unassignable {
                code: Code::InvalidChanAssign,
                cause: String::new(),
            })
        };
    }
    no
}

/// Asks for what is under the type `typ` that a value goes to: Go's
/// `newTarget`, which looks for a function type there, to infer the
/// type arguments of a generic function from. No function type is
/// built, so nothing comes of the answer. The question stays, because
/// a declared type keeps from it what it stands for: a type that is
/// later found to be inside itself is invalid only if nothing asked
/// before.
pub fn new_target(check: &Checker<'_>, typ: TypeId) {
    resolve_under(check.store, typ);
}

/// Checks that the operand `x` can be assigned to a variable of the
/// type `target` and gives an untyped operand its type: Go's
/// `assignment`. `context` says in the error what is assigned.
///
/// An untyped operand that goes into an interface, or nowhere (no
/// target, as an argument of `print` or `new`), gets its default
/// type, and untyped nil cannot go nowhere. Nothing is said of an
/// invalid operand, and every caller gives a value: none is a type, a
/// built-in function or the result of a call without one.
pub fn assignment(check: &mut Checker<'_>, x: &mut Operand, target: Option<TypeId>, context: &str) {
    if !x.is_valid() {
        return;
    }
    if !is_typed(check.store, x.typ) {
        if target.is_none() && x.typ == Basic::UntypedNil.id() {
            let msg = format!("use of untyped nil in {context}");
            error(check, span_of(check, x), Code::UntypedNilUse, msg);
            x.invalidate();
            return;
        }
        let aim = match target {
            Some(target) if !is_plain_interface(check, target) => target,
            Some(_) | None => default_type(check.store, x.typ),
        };
        match implicit(check, x, aim) {
            Ok((typ, val)) => take(check, x, typ, val),
            Err(code) => {
                let (code, how) = if code == Code::TruncatedFloat {
                    (code, " (truncated)")
                } else if code == Code::NumericOverflow {
                    (code, " (overflows)")
                } else {
                    (Code::IncompatibleAssign, "")
                };
                let msg = format!(
                    "cannot use {} as {} value in {context}{how}",
                    operand_text(check, x),
                    type_text(check, aim)
                );
                error(check, span_of(check, x), code, msg);
                x.invalidate();
                return;
            }
        }
    }
    let Some(target) = target else {
        return;
    };
    new_target(check, target);
    if let Err(Unassignable { code, cause }) = assignable_to(check, x, target, true) {
        let colon = if cause.is_empty() { "" } else { ": " };
        let msg = format!(
            "cannot use {} as {} value in {context}{colon}{cause}",
            operand_text(check, x),
            type_text(check, target)
        );
        error(check, span_of(check, x), code, msg);
        x.invalidate();
    }
}

/// Gives the constant `obj` the value of the operand `x`, and its
/// type if none is declared: Go's `initConst`.
pub fn init_const(check: &mut Checker<'_>, obj: ObjId, x: &mut Operand) {
    let declared = type_of(check, obj);
    let invalid = Basic::Invalid.id();
    let valid = |typ| is_valid(check.store, typ);
    let usable = x.is_valid() && valid(x.typ) && declared.is_none_or(valid);
    if usable && !x.is_const() {
        let msg = format!("{} is not constant", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidConstInit, msg);
    }
    if !usable || !x.is_const() {
        if declared.is_none() {
            set_type(check, obj, invalid);
        }
        return;
    }
    let typ = declared.unwrap_or(x.typ);
    set_type(check, obj, typ);
    assignment(check, x, Some(typ), "constant declaration");
    if x.is_valid() {
        check.store.objects.set_value(obj, x.val.clone());
    }
}

/// Checks that the variable `lhs` can start as the operand `x`, and
/// gives it the type of `x` if none is declared: Go's `initVar`.
/// `context` says in the error what is assigned.
///
/// The operand is invalid afterwards where it or a type is invalid,
/// which a second variable of the value asks. After `use of untyped
/// nil` Go makes it invalid too, and nothing can ask: a value that
/// two variables share is never nil.
pub fn init_var(check: &mut Checker<'_>, lhs: ObjId, x: &mut Operand, context: &str) {
    let declared = type_of(check, lhs);
    let invalid = Basic::Invalid.id();
    let valid = |typ| is_valid(check.store, typ);
    if !x.is_valid() || !valid(x.typ) || !declared.is_none_or(valid) {
        if declared.is_none() {
            set_type(check, lhs, invalid);
        }
        x.invalidate();
        return;
    }
    let typ = declared.unwrap_or_else(|| default_type(check.store, x.typ));
    if declared.is_none() && x.is_nil() {
        let msg = format!("use of untyped nil in {context}");
        error(check, span_of(check, x), Code::UntypedNilUse, msg);
        set_type(check, lhs, invalid);
        return;
    }
    set_type(check, lhs, typ);
    assignment(check, x, Some(typ), context);
}

/// A count with its unit, as Go's `measure` writes it.
fn measure(count: usize, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural}")
}

/// Checks the one value `rhs` that the variables `lhs`, two or more,
/// share: Go's `initVars` for several variables and one value.
///
/// The value is a call with as many results, or a value that comes
/// with a second one that says whether it is there, such as what a
/// channel or a map gives, for two variables. Anything else is Go's
/// `assignError`, and the variables that have no type then get the
/// invalid one.
pub fn init_vars(check: &mut Checker<'_>, lhs: &[ObjId], rhs: ExprId) {
    let context = "multiple assignment";
    let mut values = multi_expr(check, rhs, lhs.len() == 2);
    if values.len() == lhs.len() {
        for (&var, x) in lhs.iter().zip(&mut values) {
            init_var(check, var, x, context);
        }
        if let [x, ok] = &*values
            && ok
                .stand_in
                .is_some_and(|(stand_in, _)| stand_in == StandIn::OkValue)
            && x.is_valid()
            && ok.is_valid()
        {
            record_comma_ok(check, rhs, [x.typ, ok.typ]);
        }
        return;
    }
    if values.first().is_some_and(Operand::is_valid) {
        let (names, got) = (
            measure(lhs.len(), "variable"),
            measure(values.len(), "value"),
        );
        let msg = if let Built::Call(call) = kind(unparen(check.tree(), rhs)) {
            let fun = expr_text(check, Some(check.tree().get(call).fun));
            format!("assignment mismatch: {names} but {fun} returns {got}")
        } else {
            format!("assignment mismatch: {names} but {got}")
        };
        error(check, span(check, rhs), Code::WrongAssignCount, msg);
    }
    for &var in lhs {
        if type_of(check, var).is_none() {
            set_type(check, var, Basic::Invalid.id());
        }
    }
}

/// Records that the expression `e`, and what it has in parentheses,
/// gives a value of the first of `types` and one of the second that
/// says whether the first is there: Go's `recordCommaOkTypes`.
fn record_comma_ok(check: &mut Checker<'_>, mut e: ExprId, types: [TypeId; 2]) {
    let pos = span(check, e).pos;
    let empty = check.store.names.intern("");
    let vars = types.map(|typ| {
        let mut var = Object::var(VarKind::Local, pos, Some(check.pkg), empty);
        var.typ = Some(typ);
        check.store.objects.push(var)
    });
    let Some(tuple) = check.store.types.tuple(&vars) else {
        return;
    };
    loop {
        if let Some(info) = check.found() {
            info.retype(e, tuple);
        }
        let Built::Paren(paren) = kind(e) else {
            break;
        };
        e = check.tree().get(paren).x;
    }
}
