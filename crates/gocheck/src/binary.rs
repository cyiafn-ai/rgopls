//! Operators with two operands: Go's `binary` and `matchTypes` of
//! `expr.go`.

use goconstant::{Kind, Misuse, Value, binary_op, imag, make_unknown, real, sign};
use gosyntax::ast::{BinaryExpr, ExprId};
use gosyntax::token::Token;
use gotypes::{
    Info, TypeId, all_basic, has_nil, identical, is_basic, is_interface, is_type_param, is_typed,
    is_valid,
};

use crate::checker::Checker;
use crate::code::Code;
use crate::comparison::comparison;
use crate::constant::overflow;
use crate::expr::{INVALID_OP, expr};
use crate::operand::{Mode, Operand, expr_text, type_text};
use crate::report::{error, span, span_of};
use crate::shift::shift;
use crate::unary::defined_on;
use crate::untyped::convert_untyped;

/// The types that the operator `op` with two operands is defined on:
/// Go's `binaryOpPredicates`. Shifts and comparisons have their own
/// rules, and what is left then works on integers: `%`, `&`, `|`,
/// `^` and `&^`.
fn binary_operands(op: Token) -> Info {
    if op == Token::Add {
        Info::NUMERIC.or(Info::STRING)
    } else if matches!(op, Token::Sub | Token::Mul | Token::Quo) {
        Info::NUMERIC
    } else if matches!(op, Token::Land | Token::Lor) {
        Info::BOOLEAN
    } else {
        Info::INTEGER
    }
}

/// Whether `op` is a shift.
pub const fn is_shift(op: Token) -> bool {
    matches!(op, Token::Shl | Token::Shr)
}

/// Whether `op` compares.
pub const fn is_comparison(op: Token) -> bool {
    matches!(
        op,
        Token::Eql | Token::Neq | Token::Lss | Token::Leq | Token::Gtr | Token::Geq
    )
}

/// Whether `typ` is an interface that is no type parameter: Go's
/// `isNonTypeParamInterface`.
pub fn is_plain_interface(check: &Checker<'_>, typ: TypeId) -> bool {
    is_interface(check.store, typ) && !is_type_param(check.store, typ)
}

/// Whether an untyped operand among `x` and `y` may take the type
/// of the other: the `mayConvert` of Go's `matchTypes`. Go's last
/// test there, that neither is a pointer, is reached only by nil
/// and by pairs of typed operands, which have their answer before.
fn may_convert(check: &Checker<'_>, x: &Operand, y: &Operand) -> bool {
    let store = &*check.store;
    let differ = |info| all_basic(store, x.typ, info) != all_basic(store, y.typ, info);
    if (is_typed(store, x.typ) && is_typed(store, y.typ)) || differ(Info::NUMERIC) {
        return false;
    }
    if is_plain_interface(check, x.typ) || is_plain_interface(check, y.typ) {
        return true;
    }
    if differ(Info::BOOLEAN) || differ(Info::STRING) {
        return false;
    }
    if x.is_nil() {
        return has_nil(store, y.typ);
    }
    !y.is_nil() || has_nil(store, x.typ)
}

/// Gives an untyped operand among `x` and `y` the type of the
/// other where that may be: Go's `matchTypes`.
pub fn match_types(check: &mut Checker<'_>, x: &mut Operand, y: &mut Operand) {
    if !may_convert(check, x, y) {
        return;
    }
    convert_untyped(check, x, y.typ);
    if !x.is_valid() {
        return;
    }
    convert_untyped(check, y, x.typ);
    if !y.is_valid() {
        x.invalidate();
    }
}

/// Checks the operator `e` with two operands: Go's `binary`.
pub fn binary(check: &mut Checker<'_>, x: &mut Operand, binary: BinaryExpr, e: ExprId) {
    let mut y = Operand::new();
    expr(check, x, binary.x);
    expr(check, &mut y, binary.y);
    if !x.is_valid() {
        return;
    }
    if !y.is_valid() {
        x.invalidate();
        return;
    }
    let op = binary.op;
    if is_shift(op) {
        shift(check, x, &mut y, (e, binary));
        return;
    }
    match_types(check, x, &mut y);
    if !x.is_valid() {
        return;
    }
    if is_comparison(op) {
        comparison(check, x, &y, op);
        return;
    }
    if !identical(check.store, x.typ, y.typ) {
        if is_valid(check.store, x.typ) && is_valid(check.store, y.typ) {
            let msg = format!(
                "{INVALID_OP}{} (mismatched types {} and {})",
                expr_text(check, Some(e)),
                type_text(check, x.typ),
                type_text(check, y.typ)
            );
            error(check, span(check, e), Code::MismatchedTypes, msg);
        }
        x.invalidate();
        return;
    }
    if !defined_on(check, binary_operands(op), x, op) || divides_by_zero(check, x, &y, op) {
        x.invalidate();
        return;
    }
    if !x.is_const() || !y.is_const() {
        x.mode = Mode::Value;
        return;
    }
    if x.val.kind() == Kind::Unknown || y.val.kind() == Kind::Unknown {
        x.val = make_unknown();
        return;
    }
    // A division of two integers keeps an integer.
    let whole = op == Token::Quo && is_basic(check.store, x.typ, Info::INTEGER);
    let op = if whole { Token::QuoAssign } else { op };
    x.val = binary_op(&x.val, op, &y.val).unwrap_or_else(|_| make_unknown());
    x.expr = Some(e);
    overflow(check, x, binary.op_pos);
}

/// Whether `x op y` divides by a constant zero, with Go's error if
/// so. A complex divisor is zero when both of its parts are.
fn divides_by_zero(check: &mut Checker<'_>, x: &Operand, y: &Operand, op: Token) -> bool {
    if !matches!(op, Token::Quo | Token::Rem) || !y.is_const() {
        return false;
    }
    let is_zero = |val: &Value| sign(val).is_ok_and(|sign| sign == 0);
    let integers = all_basic(check.store, x.typ, Info::INTEGER);
    let mut zero = (x.is_const() || integers) && is_zero(&y.val);
    if !zero && x.is_const() && is_basic(check.store, x.typ, Info::COMPLEX) {
        let square_is_zero = |part: Result<Value, Misuse>| {
            let part = part.unwrap_or_else(|_| make_unknown());
            binary_op(&part, Token::Mul, &part).is_ok_and(|square| is_zero(&square))
        };
        zero = square_is_zero(real(&y.val)) && square_is_zero(imag(&y.val));
    }
    if zero {
        let msg = format!("{INVALID_OP}division by zero");
        error(check, span_of(check, y), Code::DivByZero, msg);
    }
    zero
}
