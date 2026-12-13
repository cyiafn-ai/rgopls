//! Operators with one operand: Go's `unary` and `op` of `expr.go`.

use goconstant::{Kind, make_unknown, unary_op};
use gosyntax::ast::{ExprId, UnaryExpr, unparen};
use gosyntax::token::Token;
use gotypes::{ChanDir, Info, NoCommon, Type, TypeId, is_type_param, settled};

use crate::ask::{all_basic, common_under_if, is_basic, under};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::overflow;
use crate::cycles::is_complete;
use crate::expr::{INVALID_OP, expr};
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{Span, error, span, span_of};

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
    let sizes = check.conf.sizes;
    let bits = unsigned.then(|| settled(check.store, |store| sizes.sizeof(store, x.typ)));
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

/// Receives from the channel `x`: the `<-` of Go's `unary`. The
/// value comes with a second one that says whether the channel gave
/// it.
fn receive(check: &mut Checker<'_>, x: &mut Operand) {
    let at = span_of(check, x);
    match chan_elem(check, at, x, true) {
        Some(elem) if is_complete(check, elem) => {
            x.mode = Mode::CommaOk;
            x.typ = elem;
            check.env.call_or_recv = true;
        }
        Some(_) | None => x.invalidate(),
    }
}

/// Whether a type with `under` under it is a channel that gives
/// values.
const fn receives(under: Type) -> bool {
    matches!(under, Type::Chan(chan) if !matches!(chan.dir, ChanDir::SendOnly))
}

/// Whether a type with `under` under it is a channel that takes
/// values.
const fn sends(under: Type) -> bool {
    matches!(under, Type::Chan(chan) if !matches!(chan.dir, ChanDir::RecvOnly))
}

/// Whether a type with `under` under it is no channel that only
/// takes values: what can be ranged over, if anything can.
pub const fn not_send_only(under: Type) -> bool {
    !matches!(under, Type::Chan(chan) if matches!(chan.dir, ChanDir::SendOnly))
}

/// The type of the elements of the channel `x` that is received
/// from, with `recv`, or sent to: Go's `chanElem`. Anything else is
/// reported at `at`.
pub fn chan_elem(check: &mut Checker<'_>, at: Span, x: &Operand, recv: bool) -> Option<TypeId> {
    let fits = if recv { receives } else { sends };
    let cause = match common_under_if(check.store, x.typ, fits) {
        Ok(chan) => {
            return if let Type::Chan(chan) = check.store.types.get(chan) {
                Some(chan.elem)
            } else {
                None
            };
        }
        Err(NoCommon::NoSpecific) => "no specific channel type".to_owned(),
        Err(NoCommon::Unfit(typ)) => {
            let chan = under(check.store, typ);
            let chan = chan.map(|under| check.store.types.get(under));
            let what = match chan {
                Some(Type::Chan(_)) if recv => "send-only channel",
                Some(Type::Chan(_)) => "receive-only channel",
                Some(_) | None => "non-channel",
            };
            format!("{what} {}", type_text(check, typ))
        }
        Err(differ) => differ.text(check.store, check.qualifier()),
    };
    let what = if recv { "receive from" } else { "send to" };
    let x_text = operand_text(check, x);
    let msg = if is_type_param(check.store, x.typ) {
        format!("{INVALID_OP}cannot {what} {x_text}: {cause}")
    } else {
        format!("{INVALID_OP}cannot {what} {cause} {x_text}")
    };
    let code = if recv {
        Code::InvalidReceive
    } else {
        Code::InvalidSend
    };
    error(check, at, code, msg);
    None
}
