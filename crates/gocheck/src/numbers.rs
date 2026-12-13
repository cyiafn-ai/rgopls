//! The built-in functions of numbers: `complex`, `real`, `imag`,
//! `min` and `max` of Go's `builtin` of `builtins.go`.

use goconstant::{binary_op, compare, imag, make_imag, make_unknown, real, sign, to_float};
use gosyntax::ast::Pos;
use gosyntax::token::Token;
use gotypes::{
    Basic, Builtin, Info, ObjKind, Object, Term, Type, TypeId, declare_type_param, is_typed,
    new_interface, set_bound, unalias,
};

use crate::ask::{all_basic, identical, is_basic, specific};
use crate::assign::assignment;
use crate::binary::match_types;
use crate::builtins::{INVALID_ARG, Site, record_builtin, under_of_plain};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text, written};
use crate::report::{error, soft_error, span, span_of};
use crate::untyped::{convert_untyped, update_expr_type};
use crate::version::Since;

/// The types of floating-point numbers and the complex types that
/// are made of two of each.
const PARTS: [(Basic, Basic); 3] = [
    (Basic::Float32, Basic::Complex64),
    (Basic::Float64, Basic::Complex128),
    (Basic::UntypedFloat, Basic::UntypedComplex),
];

/// The complex type of two parts of the type `basic`, or with
/// `part` the type of a part of the complex type `basic`.
fn paired(basic: Basic, part: bool) -> Option<Basic> {
    PARTS.iter().find_map(|&(float, complex)| {
        let (from, to) = if part {
            (complex, float)
        } else {
            (float, complex)
        };
        (from == basic).then_some(to)
    })
}

/// The type that `made` gives for the basic type under the type of
/// `x`: Go's `applyTypeFunc`. For a type parameter it is a new type
/// parameter of the same name, whose type set has what `made` gives
/// for each type of the type set of `x`, after Go's error that the
/// built-in function `id` does not take one. None where `made` gives
/// nothing for a type.
fn apply(
    check: &mut Checker<'_>,
    x: &Operand,
    (id, code): (Builtin, Code),
    made: impl Fn(Basic) -> Option<Basic>,
) -> Option<TypeId> {
    let of = |check: &mut Checker<'_>, typ| match under_of_plain(check, typ) {
        Some(Type::Basic(basic)) => made(basic).map(Basic::id),
        Some(_) | None => None,
    };
    let Type::TypeParam(param) = check.store.types.get(unalias(check.store, x.typ)) else {
        return of(check, x.typ);
    };
    let terms = specific(check.store, x.typ).filter(|terms| !terms.is_empty())?;
    let mut results = Vec::with_capacity(terms.len());
    for term in terms {
        let typ = of(check, term.typ)?;
        results.push(Term {
            tilde: term.tilde,
            typ,
        });
    }
    let msg = format!(
        "{} not supported as argument to built-in {} for go1.18 (see go.dev/issue/50937)",
        operand_text(check, x),
        id.name()
    );
    soft_error(check, span_of(check, x), code, msg);
    let name = check.store.objects.get(param.obj)?.name;
    let object = Object::new(ObjKind::TypeName, Pos::NONE, Some(check.pkg), name);
    let obj = check.store.objects.push(object);
    let union = check.store.types.union(&results);
    let bound = new_interface(check.store, &[], &[union])?;
    let result = declare_type_param(check.store, obj);
    set_bound(check.store, result, bound);
    check.store.instances.needs_cleanup(result);
    Some(result)
}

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
    let Some(made) = apply(check, x, (call.id, Code::InvalidComplex), |basic| {
        paired(basic, false)
    }) else {
        let msg = format!(
            "{INVALID_ARG}arguments have type {}, expected floating-point",
            type_text(check, x.typ)
        );
        error(check, span_of(check, x), Code::InvalidComplex, msg);
        return false;
    };
    if x.is_const() && y.is_const() {
        let sum = make_imag(&to_float(&y.val))
            .and_then(|im| binary_op(&to_float(&x.val), Token::Add, &im));
        x.val = sum.unwrap_or_else(|_| make_unknown());
    } else {
        x.mode = Mode::Value;
        record_builtin(check, call.call.fun, Some(made), &[x.typ, x.typ]);
    }
    x.typ = made;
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
    let code = if call.id == Builtin::Real {
        Code::InvalidReal
    } else {
        Code::InvalidImag
    };
    let Some(made) = apply(check, x, (call.id, code), |basic| paired(basic, true)) else {
        let msg = format!(
            "{INVALID_ARG}argument has type {}, expected complex type",
            type_text(check, x.typ)
        );
        error(check, span_of(check, x), code, msg);
        return false;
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
        record_builtin(check, call.call.fun, Some(made), &[x.typ]);
    }
    x.typ = made;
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
