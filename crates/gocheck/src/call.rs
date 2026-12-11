//! Calls: the part of Go's `callExpr` of `call.go` that is built, a
//! conversion, a call of a built-in function and a call of what is
//! no function. A call of a function and of `append` is declined.

use gosyntax::ast::{CallExpr, ExprId};
use gotypes::{Builtin, Type, TypeId, type_set, under};

use crate::assign::new_target;
use crate::built::Unchecked;
use crate::builtins::builtin;
use crate::checker::Checker;
use crate::code::Code;
use crate::conversion::conversion;
use crate::cycles::is_complete;
use crate::expr::{INVALID_OP, expr, expr_or_type};
use crate::ident::use_expr;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span, span_of, within};

/// Checks the call `call`: Go's `callExpr`.
pub fn call_expr(check: &mut Checker<'_>, x: &mut Operand, call: CallExpr, e: ExprId) {
    expr_or_type(check, x, call.fun);
    let args = check.tree().list(call.args);
    match x.mode {
        Mode::Invalid => {
            for &arg in args {
                use_expr(check, arg);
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
        }
        Mode::Builtin => match x.id {
            Some(id) if id != Builtin::Append => {
                if !builtin(check, x, call, e, id) {
                    x.invalidate();
                }
                if x.is_valid() && !x.is_const() {
                    check.env.call_or_recv = true;
                }
            }
            Some(_) | None => check.decline(Unchecked::BuiltinCall),
        },
        Mode::NoValue
        | Mode::Constant
        | Mode::Variable
        | Mode::MapIndex
        | Mode::Value
        | Mode::NilValue
        | Mode::CommaOk
        | Mode::CommaErr
        | Mode::CgoFunc => {
            // Go asks for the core type, which is the type under
            // the operand's as long as no type parameter is built.
            let under = under(check.store, x.typ).map(|under| check.store.types.get(under));
            if let Some(Type::Signature(_)) = under {
                check.decline(Unchecked::FuncCall);
            } else {
                let msg = format!(
                    "{INVALID_OP}cannot call {}: {} is not a function",
                    operand_text(check, x),
                    type_text(check, x.typ)
                );
                error(check, span_of(check, x), Code::InvalidCall, msg);
            }
            x.invalidate();
        }
    }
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
                use_expr(check, arg);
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
fn only_constrains(check: &Checker<'_>, typ: TypeId) -> bool {
    let set = under(check.store, typ).and_then(|under| type_set(check.store, under));
    set.is_some_and(|set| !set.is_method_set())
}
