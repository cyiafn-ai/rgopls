//! Comparisons: Go's `comparison` of `expr.go`.

use goconstant::{compare, make_bool};
use gosyntax::token::Token;
use gotypes::{Basic, Info, all_basic, default_type, has_nil};

use crate::assign::assignable_to;
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, expr_text, kind_of, type_text};
use crate::report::{error, span_of};
use crate::untyped::update_expr_type;

/// Why two operands cannot be compared.
struct Refusal {
    /// Whether the error is at the second operand.
    at_second: bool,
    /// The kind of error.
    code: Code,
    /// What the message says in parentheses, or nothing for Go's
    /// words about the operator.
    cause: String,
}

impl Refusal {
    /// The operator is not defined on an operand.
    const fn undefined(at_second: bool) -> Self {
        Self {
            at_second,
            code: Code::UndefinedOp,
            cause: String::new(),
        }
    }
}

/// Whether `x op y` is a comparison that Go allows. Go's test that
/// both types can be compared is left out: every type of constant
/// declarations can.
fn comparable_operands(
    check: &Checker<'_>,
    x: &Operand,
    y: &Operand,
    op: Token,
) -> Result<(), Refusal> {
    let matched = assignable_to(check, x, y.typ, false).is_ok()
        || assignable_to(check, y, x.typ, false).is_ok();
    if !matched {
        let (x, y) = (type_text(check, x.typ), type_text(check, y.typ));
        return Err(Refusal {
            at_second: true,
            code: Code::MismatchedTypes,
            cause: format!("mismatched types {x} and {y}"),
        });
    }
    let store = &*check.store;
    if !matches!(op, Token::Eql | Token::Neq) {
        let ordered = |typ| all_basic(store, typ, Info::ORDERED);
        return match (ordered(x.typ), ordered(y.typ)) {
            (true, true) => Ok(()),
            (first, _) => Err(Refusal::undefined(first)),
        };
    }
    if x.is_nil() || y.is_nil() {
        let other = if x.is_nil() { y.typ } else { x.typ };
        return if has_nil(store, other) {
            Ok(())
        } else {
            Err(Refusal::undefined(true))
        };
    }
    Ok(())
}

/// Checks the comparison of `x` and `y`: Go's `comparison`.
///
/// The result is an untyped boolean, a constant if both operands
/// are. Otherwise the operands get their default types.
pub fn comparison(check: &mut Checker<'_>, x: &mut Operand, y: &Operand, op: Token) {
    if let Err(refusal) = comparable_operands(check, x, y, op) {
        let at = if refusal.at_second { y } else { &*x };
        let cause = if refusal.cause.is_empty() {
            let kind = kind_of(check, at.typ);
            let what = if kind.is_empty() {
                type_text(check, at.typ)
            } else {
                kind.to_owned()
            };
            format!("operator {} not defined on {what}", op.as_str())
        } else {
            refusal.cause
        };
        let msg = format!(
            "{INVALID_OP}{} {} {} ({cause})",
            expr_text(check, x.expr),
            op.as_str(),
            expr_text(check, y.expr)
        );
        error(check, span_of(check, at), refusal.code, msg);
        x.invalidate();
        return;
    }
    if x.is_const() && y.is_const() {
        x.val = make_bool(compare(&x.val, op, &y.val).unwrap_or(false));
    } else {
        x.mode = Mode::Value;
        for operand in [&*x, y] {
            if let Some(expr) = operand.expr {
                let typ = default_type(check.store, operand.typ);
                update_expr_type(check, expr, typ, true);
            }
        }
    }
    x.typ = Basic::UntypedBool.id();
}
