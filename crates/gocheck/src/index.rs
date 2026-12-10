//! An index as written: Go's `index` and `isValidIndex` of
//! `index.go`. Index expressions are not built yet, so the only
//! index is the key of an element of an array or slice literal.

use goconstant::{int64_val, sign};
use gosyntax::ast::ExprId;
use gotypes::{Basic, Info, all_basic};

use crate::checker::Checker;
use crate::code::Code;
use crate::constant::representable_const;
use crate::expr::expr;
use crate::operand::{Operand, operand_text};
use crate::report::{error, span_of};
use crate::untyped::convert_untyped;

/// What every message about an argument that cannot be starts with.
const INVALID_ARG: &str = "invalid argument: ";

/// What an index is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Index {
    /// No index, after an error.
    Invalid,
    /// An integer that is known only when the program runs.
    Variable,
    /// A constant that is not negative.
    Constant(i64),
}

/// Checks the index `e`, which must be below `max` if that is not
/// negative: Go's `index`.
pub fn index(check: &mut Checker<'_>, e: ExprId, max: i64) -> Index {
    let mut x = Operand::new();
    expr(check, &mut x, e);
    if !is_valid_index(check, &mut x) {
        return Index::Invalid;
    }
    if !x.is_const() {
        return Index::Variable;
    }
    // A constant index that passed is an integer of 64 bits, or
    // unknown.
    let Ok((at, true)) = int64_val(&x.val) else {
        return Index::Invalid;
    };
    if max >= 0 && at >= max {
        let msg = format!("{INVALID_ARG}index {at} out of bounds [0:{max}]");
        error(check, span_of(check, &x), Code::InvalidIndex, msg);
        return Index::Invalid;
    }
    Index::Constant(at)
}

/// Whether the operand `x` can be an index, with Go's error if not:
/// Go's `isValidIndex` for an index that must not be negative. An
/// untyped constant becomes an `int`. The unknown value passes.
fn is_valid_index(check: &mut Checker<'_>, x: &mut Operand) -> bool {
    if !x.is_valid() {
        return false;
    }
    convert_untyped(check, x, Basic::Int.id());
    if !x.is_valid() {
        return false;
    }
    let why = if !all_basic(check.store, x.typ, Info::INTEGER) {
        "must be integer"
    } else if !x.is_const() {
        return true;
    } else if sign(&x.val).is_ok_and(|sign| sign < 0) {
        "must not be negative"
    } else if representable_const(check, &x.val, Basic::Int).is_ok() {
        return true;
    } else {
        "overflows int"
    };
    let msg = format!("{INVALID_ARG}index {} {why}", operand_text(check, x));
    error(check, span_of(check, x), Code::InvalidIndex, msg);
    false
}
