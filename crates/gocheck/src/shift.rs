//! Shifts: Go's `shift` of `expr.go`.

use goconstant::{Kind, Value, make_unknown, sign, to_int, uint64_val};
use gosyntax::ast::Pos;
use gosyntax::token::Token;
use gotypes::{Basic, Info, is_typed};

use crate::ask::{all_basic, is_basic};
use crate::binary::Operation;
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::{overflow, representable};
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, operand_text};
use crate::report::{error, span_of};
use crate::untyped::convert_untyped;
use crate::version::Since;

/// The largest count that a constant is shifted by: enough to write
/// the smallest `float64` as a shift.
const SHIFT_BOUND: u64 = 1023 - 1 + 52;

/// Reports that the operand `x` of a shift is no integer.
fn not_shiftable(check: &mut Checker<'_>, x: &mut Operand) {
    let msg = format!(
        "{INVALID_OP}shifted operand {} must be integer",
        operand_text(check, x)
    );
    error(check, span_of(check, x), Code::InvalidShiftOperand, msg);
    x.invalidate();
}

/// Reports the count `y` of a shift with the words `what`.
fn bad_count(check: &mut Checker<'_>, y: &Operand, what: &str) {
    let y_text = operand_text(check, y);
    let msg = match what {
        "must be integer" => format!("{INVALID_OP}shift count {y_text} {what}"),
        _ => format!("{INVALID_OP}{what} shift count {y_text}"),
    };
    error(check, span_of(check, y), Code::InvalidShiftCount, msg);
}

/// The count of a shift that can be one.
enum Count {
    /// A constant, as an integer.
    Constant(Value),
    /// A value that is no constant.
    Computed,
}

/// Whether the count `y` of a shift can be one, with Go's error if
/// not. A constant count becomes a `uint`, and one that is not
/// constant must be an integer, a signed one only from Go 1.13.
/// The answer is the count if it can be one.
fn shift_count(check: &mut Checker<'_>, y: &mut Operand) -> Option<Count> {
    if y.is_const() {
        // The count may be written as 1.0, but not as 1.1 or -1.
        let count = to_int(&y.val);
        if count.kind() == Kind::Int && sign(&count).is_ok_and(|sign| sign < 0) {
            bad_count(check, y, "negative");
            return None;
        }
        if !is_typed(check.store, y.typ) {
            representable(check, y, Basic::Uint);
        }
        return y.is_valid().then_some(Count::Constant(count));
    }
    if all_basic(check.store, y.typ, Info::INTEGER) {
        let signed = !all_basic(check.store, y.typ, Info::UNSIGNED);
        if signed && !check.env.lang.allows(Since::Go1_13) {
            let y_text = operand_text(check, y);
            let what = format!("{INVALID_OP}signed shift count {y_text}");
            check.verify_version(span_of(check, y), Since::Go1_13, &what);
            return None;
        }
    } else if is_typed(check.store, y.typ) {
        bad_count(check, y, "must be integer");
        return None;
    } else {
        convert_untyped(check, y, Basic::Uint.id());
    }
    y.is_valid().then_some(Count::Computed)
}

/// Checks the shift `e` of `x` by `y`: Go's `shift`.
///
/// A constant shifted by a count that is no constant has the type
/// that its context gives it, as if the shift were not there, so
/// its check waits for that type.
pub fn shift(check: &mut Checker<'_>, x: &mut Operand, y: &mut Operand, operation: Operation) {
    let whole = x.is_const().then(|| to_int(&x.val));
    let untyped = !is_typed(check.store, x.typ);
    let integer = all_basic(check.store, x.typ, Info::INTEGER);
    let whole_constant = whole.as_ref().is_some_and(|val| val.kind() == Kind::Int);
    if !(integer || untyped && whole_constant) {
        not_shiftable(check, x);
        return;
    }
    let Some(count) = shift_count(check, y) else {
        x.invalidate();
        return;
    };
    if let (Some(whole), Count::Constant(count)) = (whole, count) {
        if constant_shift(check, x, y, (whole, count), operation.op) {
            // Go reports at the operator of the expression, and
            // `x op= y` has none.
            x.expr = operation.e;
            let op_pos = operation.e.map_or(Pos::NONE, |_| operation.op_pos);
            overflow(check, x, op_pos);
        }
        return;
    }
    if x.is_const()
        && untyped
        && let (Some(lhs), Some(info)) = (x.expr, check.found())
    {
        info.amend(lhs, |slot| slot.lhs = true);
    }
    x.mode = Mode::Value;
}

/// Shifts the constant `x`, which is `whole` as an integer, by the
/// constant `y`, which is `count` as one. The answer is whether
/// there is a result that may overflow: an unknown operand gives
/// the unknown value, and a count that is too large is an error.
fn constant_shift(
    check: &mut Checker<'_>,
    x: &mut Operand,
    y: &Operand,
    (whole, count): (Value, Value),
    op: Token,
) -> bool {
    let integer = is_basic(check.store, x.typ, Info::INTEGER);
    let unknown = x.val.kind() == Kind::Unknown || y.val.kind() == Kind::Unknown;
    let by = uint64_val(&count).ok();
    let by = by.filter(|&(by, exact)| exact && by <= SHIFT_BOUND);
    let (false, Some((by, _))) = (unknown, by) else {
        if unknown {
            x.val = make_unknown();
            if !integer {
                x.typ = Basic::UntypedInt.id();
            }
        } else {
            bad_count(check, y, "invalid");
            x.invalidate();
        }
        return false;
    };
    if !integer {
        x.typ = Basic::UntypedInt.id();
    }
    let by = usize::try_from(by).unwrap_or(usize::MAX);
    x.val = goconstant::shift(&whole, op, by).unwrap_or_else(|_| make_unknown());
    true
}
