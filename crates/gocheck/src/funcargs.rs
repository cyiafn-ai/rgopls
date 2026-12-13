//! The arguments of a call of a generic function, or of a call with
//! generic functions among its arguments: the middle of Go's
//! `arguments` in `call.go`, which renames the type parameters,
//! infers the type arguments and instantiates the functions.

use gosyntax::ast::{CallExpr, ExprId};
use gotypes::{
    Argument, ArgumentKind, Signature, Type, TypeId, Uninferred, append, rename_tparams,
    substitute, type_params,
};

use crate::arguments::{Callee, Params};

use crate::built::Unchecked;
use crate::checker::Checker;
use crate::code::Code;

use crate::expr::record;
use crate::index::Indexed;

use crate::instances::Written;
use crate::operand::{Mode, Operand, expr_text};
use crate::report::{error, span, span_of, within};

use crate::version::Since;

use crate::funcinst::{Inference, inferred, instantiate_signature, uninferred_text};

/// How inference takes the operand `x` as an argument.
const fn argument(x: &Operand) -> Argument {
    let kind = match x.mode {
        Mode::Invalid => ArgumentKind::Invalid,
        Mode::Value | Mode::NilValue => ArgumentKind::Value,
        Mode::NoValue
        | Mode::Builtin
        | Mode::TypeExpr
        | Mode::Constant
        | Mode::Variable
        | Mode::MapIndex
        | Mode::CommaOk
        | Mode::CommaErr
        | Mode::CgoFunc => ArgumentKind::Other,
    };
    Argument { typ: x.typ, kind }
}

/// The type arguments given for type parameters, a hole for each
/// that is to be inferred.
type Given = Vec<Option<TypeId>>;

/// The instance of the function of a call, if it was generic, and the
/// types of the parameters with the type arguments in place.
type Inferred = (Option<TypeId>, Vec<TypeId>);

/// Reports that a call of a generic function, with type arguments
/// written or without, needs go1.18: the start of Go's `arguments`.
fn instantiation_version(check: &mut Checker<'_>, (call, e): (CallExpr, ExprId)) {
    if check.env.lang.allows(Since::Go1_18) {
        return;
    }
    if let Some(ix) = Indexed::of(check.tree(), call.fun) {
        let at = within(check, call.fun, ix.lbrack);
        check.version_error(at, Since::Go1_18, "function instantiation");
    } else {
        let at = within(check, e, call.lparen);
        check.version_error(at, Since::Go1_18, "implicit function instantiation");
    }
}

/// Gives each generic function among `args` at `generic_args` type
/// parameters of its own, and adds them and the type arguments that
/// its index expression wrote (`atargs`) to `tparams` and `targs`.
/// None where Go panics.
fn rename_generic_args(
    check: &mut Checker<'_>,
    (args, generic_args): (&mut [Operand], &[usize]),
    atargs: &[Vec<TypeId>],
    (tparams, targs): (&mut Vec<TypeId>, &mut Given),
) -> Option<()> {
    // The type arguments of the callee come first: `tparams` has only
    // those of the arguments.
    let callee = targs.len().saturating_sub(tparams.len());
    for &at in generic_args {
        let arg = args.get_mut(at)?;
        let renamed = renamed_signature(check, arg.typ)?;
        arg.typ = renamed;
        let list = type_params(check.store, renamed);
        tparams.extend_from_slice(list.of(&check.store.types.pools().types));
        if let Some(given) = atargs.get(at) {
            targs.extend(given.iter().copied().map(Some));
        }
        targs.resize(callee + tparams.len(), None);
    }
    if let Some(first) = generic_args.first().and_then(|&at| args.get(at)) {
        let at = span_of(check, first);
        check.verify_version(
            at,
            Since::Go1_21,
            "implicitly instantiated function as argument",
        );
    }
    Some(())
}

/// Reports the failed inference `why` of the call `call`, which is
/// `e`, with the arguments `args`: `in call to f, ...`.
fn report_uninferred(
    check: &mut Checker<'_>,
    (call, e): (CallExpr, ExprId),
    args: &[Operand],
    (why, renamed): (&Uninferred, &[TypeId]),
) {
    let (place, desc) = match *why {
        Uninferred::Mismatch { arg, .. } | Uninferred::Untyped { arg, .. } => {
            let Some(x) = args.get(arg) else {
                return;
            };
            (span_of(check, x), expr_text(check, x.expr))
        }
        Uninferred::Invalid | Uninferred::Unsatisfied { .. } | Uninferred::Unknown { .. } => {
            (span(check, e), String::new())
        }
    };
    if let Some(msg) = uninferred_text(check, why, renamed, &desc, false) {
        let fun = expr_text(check, Some(call.fun));
        let msg = format!("in call to {fun}, {msg}");
        error(check, place, Code::CannotInferTypeArgs, msg);
    }
}

/// Infers the type arguments of the call `call`, which is `e`, of
/// `callee` and of the generic functions among its arguments `args`
/// at `generic_args`, and instantiates them: the middle of Go's
/// `arguments`. `params` are the types of the parameters, one for
/// each argument, `adjusted` where a variadic function made them.
/// The answer is the instance of the function, if it was generic,
/// and the types of the parameters with the type arguments in place.
/// None after a failed inference, where Go checks no argument.
pub fn infer_arguments(
    check: &mut Checker<'_>,
    (call, e): (CallExpr, ExprId),
    callee: &Callee<'_>,
    (mut params, adjusted): (Vec<TypeId>, bool),
    (args, generic_args): (&mut [Operand], &[usize]),
) -> Option<Inferred> {
    let generic = callee.sig;
    let tparams = generic.map(|sig| type_params(check.store, sig));
    let tparams = tparams.map_or(&[][..], |list| list.of(&check.store.types.pools().types));
    let tparams = tparams.to_vec();
    let n = tparams.len();
    if n > 0 {
        instantiation_version(check, (call, e));
    }
    let mut targs: Given = callee.targs.iter().copied().map(Some).collect();
    targs.resize(n, None);
    let mut extra = Vec::new();
    rename_generic_args(
        check,
        (args, generic_args),
        &callee.atargs,
        (&mut extra, &mut targs),
    )?;
    let arguments: Vec<Argument> = args.iter().map(argument).collect();
    let call_of = Inference {
        tparams: &tparams,
        extra: &extra,
        targs: &targs,
        args: &arguments,
    };
    let (renamed, found) = inferred(check, &call_of, &mut params)?;
    let targs = match found {
        Ok(targs) => targs,
        Err(why) => {
            report_uninferred(check, (call, e), args, (&why, &renamed));
            return None;
        }
    };
    let pos = span(check, e).start;
    let mut made = None;
    if let (Some(generic), Some(own), true) = (generic, targs.get(..n), n > 0) {
        let written = Written {
            ix: callee.xlist,
            pos,
        };
        let inst = instantiate_signature(check, Some(call.fun), generic, own, written);
        made = Some(inst);
        params = if adjusted {
            substituted(check, (renamed.get(..n)?, own), params)?
        } else {
            Params::of(check, inst).types
        };
    }
    let mut from = n;
    for &at in generic_args {
        let arg = args.get_mut(at)?;
        let to = from + type_params(check.store, arg.typ).len();
        let written = Written { ix: None, pos };
        let own = targs.get(from..to)?;
        arg.typ = instantiate_signature(check, arg.expr, arg.typ, own, written);
        record(check, arg);
        from = to;
    }
    Some((made, params))
}

/// The generic function type `sig` with its type parameters renamed,
/// as Go gives each generic function among the arguments of a call
/// an identity of its own. None where Go panics.
fn renamed_signature(check: &mut Checker<'_>, sig: TypeId) -> Option<TypeId> {
    let Some(ctxt) = check.store.instances.checker() else {
        check.decline(Unchecked::Full);
        return None;
    };
    let tparams = type_params(check.store, sig);
    let tparams = tparams.of(&check.store.types.pools().types).to_vec();
    let mut renamed = [sig];
    let Some(new) = rename_tparams(check.store, ctxt, &tparams, &mut renamed) else {
        check.store.types.stick();
        return None;
    };
    let [renamed] = renamed;
    let Type::Signature(at) = check.store.types.get(renamed) else {
        return None;
    };
    let old = check.store.types.signature(at);
    let tparams = append(&mut check.store.types.pools_mut().types, &new);
    Some(
        check
            .store
            .types
            .push_signature(Signature { tparams, ..old }),
    )
}

/// `types` with each of `targs` in place of its type parameter of
/// `tparams`. None where Go panics.
fn substituted(
    check: &mut Checker<'_>,
    map: (&[TypeId], &[TypeId]),
    mut types: Vec<TypeId>,
) -> Option<Vec<TypeId>> {
    let ctxt = check.store.instances.checker()?;
    for typ in &mut types {
        let Some(new) = substitute(check.store, map, None, ctxt, *typ) else {
            check.store.types.stick();
            return None;
        };
        *typ = new;
    }
    Some(types)
}
