//! Operators with one operand: Go's `unary` and `op` of `expr.go`.

use goconstant::{Kind, make_unknown, unary_op};
use gosyntax::ast::{ExprId, UnaryExpr, unparen};
use gosyntax::token::Token;
use gotypes::{ChanDir, Info, Type, all_basic, is_basic, under};

use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::overflow;
use crate::cycles::is_complete;
use crate::expr::{INVALID_OP, expr};
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span, span_of};

/// What can be said to `~` where it is an operator.
const TILDE: &str = "cannot use ~ outside of interface or type constraint";

/// The types that the operator `op` with one operand is defined on:
/// Go's `unaryOpPredicates`. What is left when the operators with
/// their own rules are gone is `!`.
fn unary_operands(op: Token) -> Info {
    if matches!(op, Token::Add | Token::Sub) {
        Info::NUMERIC
    } else if op == Token::Xor {
        Info::INTEGER
    } else {
        Info::BOOLEAN
    }
}

/// Whether the operator `op`, which is defined on the types of
/// `operands`, is defined on the operand `x`, with Go's error if
/// not: Go's `op`. The parser makes no operator that Go's tables do
/// not have.
pub fn defined_on(check: &mut Checker<'_>, operands: Info, x: &Operand, op: Token) -> bool {
    if all_basic(check.store, x.typ, operands) {
        return true;
    }
    let x_text = operand_text(check, x);
    let msg = format!(
        "{INVALID_OP}operator {} not defined on {x_text}",
        op.as_str()
    );
    error(check, span_of(check, x), Code::UndefinedOp, msg);
    false
}

/// Checks the operator `e` with one operand: Go's `unary`.
pub fn unary(check: &mut Checker<'_>, x: &mut Operand, unary: UnaryExpr, e: ExprId) {
    expr(check, x, unary.x);
    if !x.is_valid() {
        return;
    }
    if unary.op == Token::And {
        let inner = unparen(check.tree(), unary.x);
        address(check, x, matches!(kind(inner), Built::Composite(_)));
        return;
    }
    if unary.op == Token::Arrow {
        receive(check, x);
        return;
    }
    let mut op = unary.op;
    if op == Token::Tilde {
        let integer = all_basic(check.store, x.typ, Info::INTEGER);
        let hint = if integer {
            " (use ^ for bitwise complement)"
        } else {
            ""
        };
        error(
            check,
            span(check, e),
            Code::UndefinedOp,
            format!("{TILDE}{hint}"),
        );
        if !integer {
            x.invalidate();
            return;
        }
        op = Token::Xor;
    }
    if !defined_on(check, unary_operands(op), x, op) {
        x.invalidate();
        return;
    }
    if !x.is_const() {
        x.mode = Mode::Value;
        return;
    }
    if x.val.kind() == Kind::Unknown {
        return;
    }
    // The complement of an unsigned value stays in its type.
    let unsigned = is_basic(check.store, x.typ, Info::UNSIGNED);
    let bits = unsigned.then(|| check.conf.sizes.sizeof(check.store, x.typ));
    let bits = bits.flatten().map_or(0, |bytes| bytes.saturating_mul(8));
    let prec = usize::try_from(bits).unwrap_or(0);
    x.val = unary_op(op, &x.val, prec).unwrap_or_else(|_| make_unknown());
    x.expr = Some(e);
    overflow(check, x, unary.op_pos);
}

/// Checks `&x`: only a variable has an address, and a composite
/// `literal`, which Go makes a variable for.
fn address(check: &mut Checker<'_>, x: &mut Operand, literal: bool) {
    if literal || x.mode == Mode::Variable {
        x.mode = Mode::Value;
        x.typ = check.store.types.push(Type::Pointer(x.typ));
    } else {
        let x_text = operand_text(check, x);
        let msg = format!("{INVALID_OP}cannot take address of {x_text}");
        error(check, span_of(check, x), Code::UnaddressableOperand, msg);
        x.invalidate();
    }
}

/// Receives from the channel `x`: the `<-` of Go's `unary` and its
/// `chanElem`. The value comes with a second one that says whether
/// the channel gave it.
fn receive(check: &mut Checker<'_>, x: &mut Operand) {
    let store = &*check.store;
    let chan = under(store, x.typ).map(|under| store.types.get(under));
    let cause = match chan {
        Some(Type::Chan(chan)) if chan.dir != ChanDir::SendOnly => {
            if is_complete(check, chan.elem) {
                x.mode = Mode::CommaOk;
                x.typ = chan.elem;
                check.env.call_or_recv = true;
            } else {
                x.invalidate();
            }
            return;
        }
        Some(Type::Chan(_)) => "send-only channel",
        Some(_) | None => "non-channel",
    };
    let msg = format!(
        "{INVALID_OP}cannot receive from {cause} {} {}",
        type_text(check, x.typ),
        operand_text(check, x)
    );
    error(check, span_of(check, x), Code::InvalidReceive, msg);
    x.invalidate();
}
