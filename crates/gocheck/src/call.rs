//! Calls: Go's `callExpr` of `call.go` while no function is generic:
//! a conversion, a call of a built-in function, of a function and of
//! what is no function.

use gosyntax::ast::{CallExpr, ExprId};
use gotypes::{
    Basic, Builtin, NoCommon, Type, TypeId, is_parameterized, is_type_param, type_params,
};

use crate::arguments::{Callee, arguments, generic_expr_list};
use crate::ask::{common_under_if, type_set, under};
use crate::assign::aim_at;
use crate::builtins::builtin;
use crate::checker::Checker;
use crate::code::Code;
use crate::conversion::conversion;
use crate::cycles::is_complete;
use crate::deep::nested;
use crate::expr::{
    Desc, ExprKind, INVALID_OP, expr_or_type, expr_to, is_generic_function, non_generic, record,
};
use crate::funcinst::instantiate_signature;
use crate::ident::use_expr;
use crate::index::{Indexed, index_expr};
use crate::instances::Written;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{at, error, span, span_of, within};
use crate::typexpr::type_list;
use crate::version::Since;

/// Checks the call `call`, which is `e`: Go's `callExpr`. The answer
/// says what the call is as a statement: a conversion, a call of a
/// function, or what the built-in function is.
///
/// The call is the expression of the operand, but for a conversion
/// to a generic type, which Go leaves at the type: an error about
/// the operand is then at the type.
pub fn call_expr(check: &mut Checker<'_>, x: &mut Operand, call: CallExpr, e: ExprId) -> ExprKind {
    // A generic function with type arguments is instantiated with
    // its call, where the arguments help to infer the rest.
    let mut ix = Indexed::of(check.tree(), call.fun);
    if let Some(index) = ix {
        let mut inst = false;
        nested(check, |checker| {
            inst = index_expr(checker, x, index);
            x.expr = Some(call.fun);
            record(checker, x);
        });
        if !inst {
            ix = None;
        }
    } else {
        expr_or_type(check, x, call.fun, true);
    }
    if x.mode == Mode::TypeExpr {
        non_generic(check, None, x);
        if !x.is_valid() {
            return ExprKind::Conversion;
        }
    }
    let kind = called(check, x, (call, e), ix);
    x.expr = Some(e);
    x.stand_in = None;
    kind
}

/// [`call_expr`] once the operand `x` is what is called, and `ix`
/// gives a generic function its type arguments.
fn called(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (call, e): (CallExpr, ExprId),
    ix: Option<Indexed<'_>>,
) -> ExprKind {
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
                Ok(sig) => {
                    func_call(check, x, (call, e), sig, ix);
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

/// The function `sig` that `call` calls, with the type arguments that
/// `ix` writes: instantiated where they are all there, and handed on
/// to inference where some are missing. None after an error.
fn callee<'t>(
    check: &mut Checker<'_>,
    call: CallExpr,
    sig: TypeId,
    ix: Option<Indexed<'t>>,
) -> Option<Callee<'t>> {
    let mut callee = Callee::plain(check, sig);
    let Some(ix) = ix else {
        return Some(callee);
    };
    let targs = type_list(check, ix)?;
    let want = type_params(check.store, sig).len();
    let got = targs.len();
    if got > want {
        let extra = ix.indices().nth(want).unwrap_or(ix.e);
        let msg = format!("got {got} type arguments but want {want}");
        error(check, span(check, extra), Code::WrongTypeArgCount, msg);
        return None;
    }
    if got == want && want > 0 {
        check.verify_version(
            at(check, ix.lbrack),
            Since::Go1_18,
            "function instantiation",
        );
        let pos = span(check, ix.e).start;
        let written = Written { ix: Some(ix), pos };
        let made = instantiate_signature(check, Some(call.fun), sig, &targs, written);
        callee = Callee::plain(check, made);
    } else {
        callee.targs = targs;
        callee.xlist = Some(ix);
    }
    Some(callee)
}

/// Checks the call `call`, which is `e`, of the function `x` of the
/// type `sig`, to which `ix` gives type arguments, and gives `x` what
/// it returns: the end of Go's `callExpr`. Go gives a call of cgo a
/// second value, the error, and cgo needs an import.
fn func_call(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (call, e): (CallExpr, ExprId),
    sig: TypeId,
    ix: Option<Indexed<'_>>,
) {
    let was_generic = is_generic_function(check.store, sig);
    let Some(mut callee) = callee(check, call, sig, ix) else {
        return no_call(check, x, call);
    };
    let (mut args, atargs) = generic_expr_list(check, check.tree().list(call.args));
    callee.atargs = atargs;
    let made = arguments(check, (call, e), &callee, &mut args);
    let sig = made.or(callee.sig).unwrap_or(sig);
    let generic = is_generic_function(check.store, sig);
    if was_generic
        && !generic
        && let Some(info) = check.found()
    {
        info.record(call.fun, Mode::Value, sig, None);
    }
    let Type::Signature(at) = check.store.types.get(sig) else {
        return;
    };
    let signature = check.store.types.signature(at);
    let results = check.store.types.vars(signature.results);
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
            x.typ = signature.results.unwrap_or_else(|| Basic::Invalid.id());
        }
    }
    check.env.call_or_recv = true;
    // A failed inference leaves the result with type parameters, which
    // no operand can have.
    if x.mode == Mode::Value && generic {
        let tparams = type_params(check.store, sig);
        let tparams = tparams.of(&check.store.types.pools().types).to_vec();
        match is_parameterized(check.store, &tparams, x.typ) {
            Some(false) => {}
            Some(true) => x.invalidate(),
            None => check.store.types.stick(),
        }
    }
}

/// Notes what the arguments of the call `call` refer to and makes `x`
/// invalid: a call whose type arguments are wrong.
fn no_call(check: &mut Checker<'_>, x: &mut Operand, call: CallExpr) {
    for &arg in check.tree().list(call.args) {
        use_expr(check, arg, false);
    }
    x.invalidate();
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
            let to = aim_at(check, target, Desc::Text(&"conversion"));
            expr_to(check, to.as_ref(), x, arg);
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
