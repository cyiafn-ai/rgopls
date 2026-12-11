//! Type assertions `x.(T)`: the case of Go's `exprInternal` for a
//! `TypeAssertExpr` and its `typeAssertion`.

use gosyntax::ast::{ExprId, Id, TypeAssertExpr};
use gotypes::{TypeId, assertion_lacks, is_interface, is_valid, missing_cause};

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
    if !is_interface(check.store, x.typ) {
        let msg = format!("{INVALID_OP}{} is not an interface", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidAssert, msg);
        x.invalidate();
        return;
    }
    let typ = var_type(check, written);
    if !is_valid(check.store, typ) || !is_complete(check, typ) {
        x.invalidate();
        return;
    }
    impossible(check, x, typ, e);
    x.mode = Mode::CommaOk;
    x.typ = typ;
}

/// Reports that a value of the interface type of `x` can never have
/// the type `typ`, if it cannot: Go's `typeAssertion` outside a type
/// switch.
fn impossible(check: &mut Checker<'_>, x: &Operand, typ: TypeId, e: ExprId) {
    declare_wanted(check, (typ, x.typ), Asker::Assertion);
    let store = &*check.store;
    let Some(lacking) = assertion_lacks(store, x.typ, typ) else {
        return;
    };
    let cause = missing_cause(store, typ, &lacking, check.qualifier()).unwrap_or_default();
    let msg = format!(
        "impossible type assertion: {}\n\t{} does not implement {} {cause}",
        expr_text(check, Some(e)),
        type_text(check, typ),
        type_text(check, x.typ),
    );
    error(check, span(check, e), Code::ImpossibleAssert, msg);
}
