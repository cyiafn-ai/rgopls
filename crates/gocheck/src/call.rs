//! Calls: Go's `callExpr` of `call.go` while no function is generic:
//! a conversion, a call of a built-in function, of a function and of
//! what is no function.

use gosyntax::ast::{CallExpr, ExprId};
use gotypes::{Basic, Builtin, NoCommon, Signature, Type, TypeId, is_type_param};

use crate::arguments::{Params, arguments, generic_expr_list};
use crate::ask::{common_under_if, type_set, under};
use crate::assign::new_target;
use crate::builtins::builtin;
use crate::checker::Checker;
use crate::code::Code;
use crate::conversion::conversion;
use crate::cycles::is_complete;
use crate::expr::{ExprKind, INVALID_OP, expr, expr_or_type, non_generic};
use crate::ident::use_expr;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span, span_of, within};

/// Checks the call `call`, which is `e`: Go's `callExpr`. The answer
/// says what the call is as a statement: a conversion, a call of a
/// function, or what the built-in function is.
///
/// The call is the expression of the operand, but for a conversion
/// to a generic type, which Go leaves at the type: an error about
/// the operand is then at the type.
pub fn call_expr(check: &mut Checker<'_>, x: &mut Operand, call: CallExpr, e: ExprId) -> ExprKind {
    expr_or_type(check, x, call.fun, true);
    if x.mode == Mode::TypeExpr {
        non_generic(check, x);
        if !x.is_valid() {
            return ExprKind::Conversion;
        }
    }
    let kind = called(check, x, call, e);
    x.expr = Some(e);
    x.stand_in = None;
    kind
}

/// [`call_expr`] once the operand `x` is what is called.
fn called(check: &mut Checker<'_>, x: &mut Operand, call: CallExpr, e: ExprId) -> ExprKind {
    let args = check.tree().list(call.args);
    match x.mode {
        Mode::Invalid => {
            for &arg in args {
                use_expr(check, arg, false);
            }
        }
        Mode::TypeExpr => {
            let target = x.typ;
            x.invalidate();
            // No value is converted to a type that is not read to
            // its end yet.
            if is_complete(check, target) {
                convert(check, x, target, (call, e));
            }
            return ExprKind::Conversion;
        }
        Mode::Builtin => {
            let id = x.id;
            if !id.is_some_and(|id| builtin(check, x, call, e, id)) {
                x.invalidate();
            }
            if x.is_valid() && !x.is_const() {
                check.env.call_or_recv = true;
            }
            if id.is_some_and(Builtin::is_statement) {
                return ExprKind::Statement;
            }
            return ExprKind::Expression;
        }
        Mode::NoValue
        | Mode::Constant
        | Mode::Variable
        | Mode::MapIndex
        | Mode::Value
        | Mode::NilValue
        | Mode::CommaOk
        | Mode::CommaErr
        | Mode::CgoFunc => {
            // The types of a type set must share a function type.
            let why = match common_under_if(check.store, x.typ, |under| {
                matches!(under, Type::Signature(_))
            }) {
                Ok(under) => {
                    if let Type::Signature(sig) = check.store.types.get(under) {
                        let sig = check.store.types.signature(sig);
                        func_call(check, x, (call, e), sig);
                    }
                    return ExprKind::Statement;
                }
                Err(NoCommon::Unfit(typ)) => {
                    format!("{} is not a function", type_text(check, typ))
                }
                Err(none) => none.text(check.store, check.qualifier()),
            };
            let msg = format!("{INVALID_OP}cannot call {}: {why}", operand_text(check, x));
            error(check, span_of(check, x), Code::InvalidCall, msg);
            x.invalidate();
        }
    }
    ExprKind::Statement
}

/// Checks the call `call`, which is `e`, of the function `x` of the
/// type `sig`, and gives `x` what it returns: the end of Go's
/// `callExpr`. Go gives a call of cgo a second value, the error, and
/// cgo needs an import.
fn func_call(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (call, e): (CallExpr, ExprId),
    sig: Signature,
) {
    let mut args = generic_expr_list(check, check.tree().list(call.args));
    arguments(check, (call, e), &Params::of(check, sig), &mut args);
    let results = check.store.types.vars(sig.results);
    let first = results.first().copied();
    match (results.len(), first) {
        (0, _) | (_, None) => {
            x.mode = Mode::NoValue;
        }
        (1, Some(result)) => {
            x.mode = Mode::Value;
            let typ = check
                .store
                .objects
                .get(result)
                .and_then(|result| result.typ);
            let typ = typ.unwrap_or_else(|| Basic::Invalid.id());
            if !is_complete(check, typ) {
                x.invalidate();
                return;
            }
            x.typ = typ;
        }
        (_, Some(_)) => {
            x.mode = Mode::Value;
            x.typ = sig.results.unwrap_or_else(|| Basic::Invalid.id());
        }
    }
    check.env.call_or_recv = true;
}

/// Checks the conversion `call` to the type `target`: the
/// arguments, of which there must be one, and what it is
/// converted to. Only an error writes the text of the type.
fn convert(
    check: &mut Checker<'_>,
    x: &mut Operand,
    target: TypeId,
    (call, e): (CallExpr, ExprId),
) {
    let args = check.tree().list(call.args);
    // What the message says before and after the type.
    let (at, code, before, after) = match args {
        [] => (
            within(check, e, call.rparen),
            Code::WrongArgCount,
            "missing argument in conversion to ",
            "",
        ),
        &[arg] => {
            new_target(check, target);
            expr(check, x, arg);
            if !x.is_valid() {
                return;
            }
            if call.ellipsis.is_valid() {
                let code = Code::BadDotDotDotSyntax;
                (
                    span(check, arg),
                    code,
                    "invalid use of ... in conversion to ",
                    "",
                )
            } else if only_constrains(check, target) {
                (
                    span(check, e),
                    Code::MisplacedConstraintIface,
                    "cannot use interface ",
                    " in conversion (contains specific type constraints or is comparable)",
                )
            } else {
                conversion(check, x, target);
                return;
            }
        }
        [.., last] => {
            for &arg in args {
                use_expr(check, arg, false);
            }
            (
                span(check, *last),
                Code::WrongArgCount,
                "too many arguments in conversion to ",
                "",
            )
        }
    };
    let msg = format!("{before}{}{after}", type_text(check, target));
    error(check, at, code, msg);
}

/// Whether `typ` is an interface that is more than a set of
/// methods, which only a constraint can be.
fn only_constrains(check: &mut Checker<'_>, typ: TypeId) -> bool {
    let Some(under) = under(check.store, typ) else {
        return false;
    };
    if is_type_param(check.store, typ) {
        return false;
    }
    type_set(check.store, under).is_some_and(|set| !set.is_method_set())
}
