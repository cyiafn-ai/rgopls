//! Type assertions `x.(T)`: the case of Go's `exprInternal` for a
//! `TypeAssertExpr` and its `typeAssertion`.

use gosyntax::ast::{ExprId, Id, TypeAssertExpr};
use gotypes::{TypeId, is_type_param, is_valid, missing_cause, settled};

use crate::ask::{assertion_lacks, is_interface};
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::is_complete;
use crate::expr::{INVALID_OP, expr};
use crate::funcs::{Asker, declare_wanted};
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of};
use crate::typexpr::var_type;

/// Checks the type assertion `assert`, which is `e`. Without type
/// parameters no value has the type of one, so Go's error for that
/// is not here.
pub fn type_assert(
    check: &mut Checker<'_>,
    x: &mut Operand,
    assert: Id<TypeAssertExpr>,
    e: ExprId,
) {
    let node = check.tree().get(assert);
    expr(check, x, node.x);
    if x.mode == Mode::Invalid {
        return;
    }
    let Some(written) = node.ty else {
        let msg = "use of .(type) outside type switch".to_owned();
        error(check, span(check, e), Code::BadTypeKeyword, msg);
        x.invalidate();
        return;
    };
    let param = is_type_param(check.store, x.typ);
    if param || !is_interface(check.store, x.typ) {
        let x_text = operand_text(check, x);
        let msg = if param {
            format!("{INVALID_OP}cannot use type assertion on type parameter value {x_text}")
        } else {
            format!("{INVALID_OP}{x_text} is not an interface")
        };
        error(check, span_of(check, x), Code::InvalidAssert, msg);
        x.invalidate();
        return;
    }
    let typ = var_type(check, written);
    if !is_valid(check.store, typ) || !is_complete(check, typ) {
        x.invalidate();
        return;
    }
    type_assertion(check, x, typ, (e, Assertion::Expr));
    x.mode = Mode::CommaOk;
    x.typ = typ;
}

/// Where a type is asserted of a value: Go's `typeSwitch` argument.
#[derive(Clone, Copy)]
pub enum Assertion {
    /// A type assertion `x.(T)`.
    Expr,
    /// A case of a type switch.
    Case,
}

/// Reports that the value `x` of an interface type can never have
/// the type `typ`, which `e` asserts, if it cannot: Go's
/// `typeAssertion`.
pub fn type_assertion(
    check: &mut Checker<'_>,
    x: &Operand,
    typ: TypeId,
    (e, kind): (ExprId, Assertion),
) {
    declare_wanted(check, (typ, x.typ), Asker::Assertion);
    let Some(lacking) = assertion_lacks(check.store, x.typ, typ) else {
        return;
    };
    let qualifier = check.qualifier();
    let cause = settled(check.store, |store| {
        missing_cause(store, typ, &lacking, qualifier)
    });
    let cause = cause.unwrap_or_default();
    let asserted = expr_text(check, Some(e));
    let typ = type_text(check, typ);
    let msg = match kind {
        Assertion::Expr => {
            let face = type_text(check, x.typ);
            format!(
                "impossible type assertion: {asserted}\n\t{typ} does not implement {face} {cause}"
            )
        }
        Assertion::Case => {
            let x = operand_text(check, x);
            format!(
                "impossible type switch case: {asserted}\n\t{x} cannot have dynamic type {typ} {cause}"
            )
        }
    };
    error(check, span(check, e), Code::ImpossibleAssert, msg);
}
