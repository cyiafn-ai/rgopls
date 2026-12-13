//! The built-in functions of numbers: `complex`, `real`, `imag`,
//! `min` and `max` of Go's `builtin` of `builtins.go`.

use goconstant::{binary_op, compare, imag, make_imag, make_unknown, real, sign, to_float};
use gosyntax::token::Token;
use gotypes::{Basic, Builtin, Info, Type, is_typed};

use crate::ask::{all_basic, identical, is_basic};
use crate::assign::assignment;
use crate::binary::match_types;
use crate::builtins::{INVALID_ARG, Site, record_builtin, under_of_plain};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text, written};
use crate::report::{error, span, span_of};
use crate::untyped::{convert_untyped, update_expr_type};
use crate::version::Since;

/// `complex(x, y)`.
pub fn complex(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    let Some(y) = call.args.get_mut(1) else {
        return false;
    };
    let store = &*check.store;
    match (is_typed(store, x.typ), is_typed(store, y.typ)) {
        (true, true) => {}
        (false, true) => convert_untyped(check, x, y.typ),
        (true, false) => convert_untyped(check, y, x.typ),
        (false, false) if x.is_const() && y.is_const() => {
            for operand in [&mut *x, &mut *y] {
                let real = imag(&operand.val).and_then(|part| sign(&part)) == Ok(0);
                if is_basic(check.store, operand.typ, Info::NUMERIC) && real {
                    operand.typ = Basic::UntypedFloat.id();
                }
            }
        }
        (false, false) => {
            convert_untyped(check, x, Basic::Float64.id());
            convert_untyped(check, y, Basic::Float64.id());
        }
    }
    if !x.is_valid() || !y.is_valid() {
        return false;
    }
    if !identical(check.store, x.typ, y.typ) {
        let msg = format!(
            "{INVALID_OP}{} (mismatched types {} and {})",
            expr_text(check, Some(call.e)),
            type_text(check, x.typ),
            type_text(check, y.typ)
        );
        error(check, span_of(check, x), Code::InvalidComplex, msg);
        return false;
    }
    let made = match under_of_plain(check, x.typ) {
        Some(Type::Basic(Basic::Float32)) => Basic::Complex64,
        Some(Type::Basic(Basic::Float64)) => Basic::Complex128,
        Some(Type::Basic(Basic::UntypedFloat)) => Basic::UntypedComplex,
        Some(_) | None => {
            let msg = format!(
                "{INVALID_ARG}arguments have type {}, expected floating-point",
                type_text(check, x.typ)
            );
            error(check, span_of(check, x), Code::InvalidComplex, msg);
            return false;
        }
    };
    if x.is_const() && y.is_const() {
        let sum = make_imag(&to_float(&y.val))
            .and_then(|im| binary_op(&to_float(&x.val), Token::Add, &im));
        x.val = sum.unwrap_or_else(|_| make_unknown());
    } else {
        x.mode = Mode::Value;
        record_builtin(check, call.call.fun, Some(made.id()), &[x.typ, x.typ]);
    }
    x.typ = made.id();
    true
}

/// `real(x)` and `imag(x)`.
pub fn part(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    if !is_typed(check.store, x.typ) {
        if !x.is_const() {
            convert_untyped(check, x, Basic::Complex128.id());
            if !x.is_valid() {
                return false;
            }
        } else if is_basic(check.store, x.typ, Info::NUMERIC) {
            x.typ = Basic::UntypedComplex.id();
        }
    }
    let made = match under_of_plain(check, x.typ) {
        Some(Type::Basic(Basic::Complex64)) => Basic::Float32,
        Some(Type::Basic(Basic::Complex128)) => Basic::Float64,
        Some(Type::Basic(Basic::UntypedComplex)) => Basic::UntypedFloat,
        Some(_) | None => {
            let code = if call.id == Builtin::Real {
                Code::InvalidReal
            } else {
                Code::InvalidImag
            };
            let msg = format!(
                "{INVALID_ARG}argument has type {}, expected complex type",
                type_text(check, x.typ)
            );
            error(check, span_of(check, x), code, msg);
            return false;
        }
    };
    if x.is_const() {
        let value = if call.id == Builtin::Real {
            real(&x.val)
        } else {
            imag(&x.val)
        };
        x.val = value.unwrap_or_else(|_| make_unknown());
    } else {
        x.mode = Mode::Value;
        record_builtin(check, call.call.fun, Some(made.id()), &[x.typ]);
    }
    x.typ = made.id();
    true
}

/// `min(x, ..)` and `max(x, ..)`.
pub fn extreme(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    let name = call.id.name();
    check.verify_version(
        span(check, call.call.fun),
        Since::Go1_21,
        &format!("built-in {name}"),
    );
    let op = if call.id == Builtin::Max {
        Token::Gtr
    } else {
        Token::Lss
    };
    for place in 0..call.args.len() {
        let Some(a) = call.args.get_mut(place) else {
            return false;
        };
        if !fold(check, x, (a, place == 0), op) {
            return false;
        }
    }
    if !x.is_const() {
        x.mode = Mode::Value;
        let any = check.store.universe.empty_interface;
        assignment(check, x, Some(any), &format!("argument to built-in {name}"));
        if !x.is_valid() {
            return false;
        }
    }
    for a in &call.args {
        if let Some(e) = a.expr {
            update_expr_type(check, e, x.typ, true);
        }
    }
    if !x.is_const() {
        let params = vec![x.typ; call.args.len()];
        record_builtin(check, call.call.fun, Some(x.typ), &params);
    }
    true
}

/// Takes the argument `a` of `min` or `max` into the result `x`, which
/// holds the first one already.
fn fold(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (a, first): (&mut Operand, bool),
    op: Token,
) -> bool {
    if !all_basic(check.store, a.typ, Info::ORDERED) {
        let msg = format!("{INVALID_ARG}{} cannot be ordered", operand_text(check, a));
        error(check, span_of(check, a), Code::InvalidMinMaxOperand, msg);
        return false;
    }
    if first {
        return true;
    }
    match_types(check, x, a);
    if !x.is_valid() {
        return false;
    }
    if !identical(check.store, x.typ, a.typ) {
        let msg = format!(
            "{INVALID_ARG}mismatched types {} (previous argument) and {} (type of {})",
            type_text(check, x.typ),
            type_text(check, a.typ),
            written(check, a)
        );
        error(check, span_of(check, a), Code::MismatchedTypes, msg);
        return false;
    }
    if x.is_const() && a.is_const() {
        if compare(&a.val, op, &x.val) == Ok(true) {
            *x = a.clone();
        }
    } else {
        x.mode = Mode::Value;
    }
    true
}
