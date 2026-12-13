//! Operators with two operands: Go's `binary` and `matchTypes` of
//! `expr.go`.

use goconstant::{Kind, Misuse, Value, binary_op, imag, make_unknown, real, sign};
use gosyntax::ast::{BinaryExpr, ExprId, Pos};
use gosyntax::token::Token;
use gotypes::{Info, Store, TypeId, is_type_param, is_typed, is_valid, settled};

use crate::ask::{all_basic, identical, is_basic, is_interface};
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
pub fn is_plain_interface(check: &mut Checker<'_>, typ: TypeId) -> bool {
    is_interface(check.store, typ) && !is_type_param(check.store, typ)
}

/// Whether an untyped operand among `x` and `y` may take the type
/// of the other: the `mayConvert` of Go's `matchTypes`. Go's last
/// test there, that neither is a pointer, is reached only by nil
/// and by pairs of typed operands, which have their answer before.
fn may_convert(store: &Store, x: &Operand, y: &Operand) -> bool {
    let all = |typ, info| gotypes::all_basic(store, typ, info);
    let differ = |info| all(x.typ, info) != all(y.typ, info);
    if (is_typed(store, x.typ) && is_typed(store, y.typ)) || differ(Info::NUMERIC) {
        return false;
    }
    let plain = |typ| gotypes::is_interface(store, typ) && !is_type_param(store, typ);
    if plain(x.typ) || plain(y.typ) {
        return true;
    }
    if differ(Info::BOOLEAN) || differ(Info::STRING) {
        return false;
    }
    if x.is_nil() {
        return gotypes::has_nil(store, y.typ);
    }
    !y.is_nil() || gotypes::has_nil(store, x.typ)
}

/// Gives an untyped operand among `x` and `y` the type of the
/// other where that may be: Go's `matchTypes`.
pub fn match_types(check: &mut Checker<'_>, x: &mut Operand, y: &mut Operand) {
    // The questions of `may_convert` are asked as one.
    if !settled(check.store, |store| may_convert(store, x, y)) {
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

/// An operator with two operands: Go's arguments of `binary`.
#[derive(Clone, Copy, Debug)]
pub struct Operation {
    /// The expression, or none for the operator of an assignment
    /// (`x += y`) or of `x++`.
    pub e: Option<ExprId>,
    /// The operator.
    pub op: Token,
    /// Where the operator is.
    pub op_pos: Pos,
    /// The first operand as written.
    pub lhs: ExprId,
    /// The second operand as written, or none for the `1` of `x++`.
    pub rhs: Option<ExprId>,
}

/// Checks the operator `e` with two operands: Go's `binary`.
pub fn binary(check: &mut Checker<'_>, x: &mut Operand, binary: BinaryExpr, e: ExprId) {
    let mut y = Operand::new();
    expr(check, x, binary.x);
    expr(check, &mut y, binary.y);
    let operation = Operation {
        e: Some(e),
        op: binary.op,
        op_pos: binary.op_pos,
        lhs: binary.x,
        rhs: Some(binary.y),
    };
    operate(check, x, &mut y, operation);
}

/// Applies the operation `operation` to the checked operands `x` and
/// `y`: Go's `binary` after it has checked them. The result is in
/// `x`.
pub fn operate(check: &mut Checker<'_>, x: &mut Operand, y: &mut Operand, operation: Operation) {
    if !x.is_valid() {
        return;
    }
    if !y.is_valid() {
        x.invalidate();
        return;
    }
    let op = operation.op;
    if is_shift(op) {
        shift(check, x, y, operation);
        return;
    }
    match_types(check, x, y);
    if !x.is_valid() {
        return;
    }
    if is_comparison(op) {
        comparison(check, x, y, op);
        return;
    }
    if !identical(check.store, x.typ, y.typ) {
        if is_valid(check.store, x.typ) && is_valid(check.store, y.typ) {
            mismatched(check, x, y, operation);
        }
        x.invalidate();
        return;
    }
    if !defined_on(check, binary_operands(op), x, op) || divides_by_zero(check, x, y, op) {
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
    x.expr = operation.e;
    overflow(check, x, operation.op_pos);
}

/// The text of the assignment `operation`, such as `x += y`, which Go
/// writes for an operation that is no expression.
fn assign_text(check: &Checker<'_>, operation: Operation) -> String {
    let rhs = operation
        .rhs
        .map_or_else(|| "1".to_owned(), |rhs| expr_text(check, Some(rhs)));
    format!(
        "{} {}= {rhs}",
        expr_text(check, Some(operation.lhs)),
        operation.op.as_str()
    )
}

/// Reports that the operands `x` and `y` of `operation` have types
/// that differ. An assignment writes its operator with the `=`.
fn mismatched(check: &mut Checker<'_>, x: &Operand, y: &Operand, operation: Operation) {
    let (at, text) = operation.e.map_or_else(
        || (span_of(check, x), assign_text(check, operation)),
        |e| (span(check, e), expr_text(check, Some(e))),
    );
    let msg = format!(
        "{INVALID_OP}{text} (mismatched types {} and {})",
        type_text(check, x.typ),
        type_text(check, y.typ)
    );
    error(check, at, Code::MismatchedTypes, msg);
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
