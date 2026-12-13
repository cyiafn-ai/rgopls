//! Instances of generic functions: Go's `funcInst` and
//! `instantiateSignature` of `call.go`, and the error of a failed
//! inference.

use gosyntax::ast::{ExprId, Pos};
use gotypes::{
    Argument, ArgumentKind, Basic, Call, SelectionKind, Signature, Type, TypeId, Uninferred,
    Wording, append, infer, rename_tparams, type_params,
};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::expr::Target;
use crate::index::Indexed;
use crate::info::Instantiation;
use crate::instances::{SigInstance, Written, generic_name, make_instance};
use crate::operand::Operand;
use crate::report::{Span, error, span, span_of, within};
use crate::typexpr::type_list;
use crate::version::Since;

/// Instantiates the generic function `x` with the type arguments that
/// `ix` gives, if any, and infers the missing ones from `target`, the
/// function type `x` is assigned to: Go's `funcInst`. `pos` is where
/// the expression starts.
///
/// Without `infer`, type arguments that are too few are given back
/// and `x` stays as it is. After an error `x` is invalid.
pub fn func_inst(
    check: &mut Checker<'_>,
    target: Option<&Target<'_>>,
    (pos, ix): (Pos, Option<Indexed<'_>>),
    x: &mut Operand,
    infer: bool,
) -> Option<Vec<TypeId>> {
    let at = if let Some(ix) = ix {
        x.expr = Some(ix.e);
        within(check, ix.e, ix.lbrack)
    } else {
        Span::at(pos)
    };
    let version_error = !check.verify_version(at, Since::Go1_18, "function instantiation");
    let written = ix.map_or_else(|| Some(Vec::new()), |ix| type_list(check, ix));
    let Some(mut targs) = written else {
        x.invalidate();
        return None;
    };
    let generic = x.typ;
    let tparams = type_params(check.store, generic);
    let want = tparams.len();
    let got = targs.len();
    if got > want {
        let last = ix.and_then(|ix| ix.indices().nth(got - 1));
        let at = last.map_or(at, |last| span(check, last));
        let msg = format!("got {got} type arguments but want {want}");
        error(check, at, Code::WrongTypeArgCount, msg);
        x.invalidate();
        return None;
    }
    if got < want {
        if !infer {
            return Some(targs);
        }
        let Some(inferred) = reverse(
            check,
            target,
            (pos, at, version_error),
            (x, ix.is_some()),
            &targs,
        ) else {
            x.invalidate();
            return None;
        };
        targs = inferred;
    }
    let start = span_of(check, x).start;
    let written = Written { ix, pos: start };
    // A generic function is a value already.
    x.typ = instantiate_signature(check, x.expr, generic, &targs, written);
    None
}

/// The type arguments of the generic function `x`, of which `targs`
/// are given, inferred from the function type of `target` as if `x`
/// were the argument of a call the other way round: the rest of Go's
/// `funcInst`. None after an error, which is at `pos`, where the
/// expression starts, unless the target does not fit. A version error
/// goes at `at`, unless `version_error` says one was reported there;
/// `partial` says whether there are type arguments.
fn reverse(
    check: &mut Checker<'_>,
    target: Option<&Target<'_>>,
    (pos, at, version_error): (Pos, Span, bool),
    (x, partial): (&Operand, bool),
    targs: &[TypeId],
) -> Option<Vec<TypeId>> {
    let generic = x.typ;
    let mut params = Vec::new();
    let mut args = Vec::new();
    if let Some(target) = target {
        if !version_error && !check.env.lang.allows(Since::Go1_21) {
            let what = if partial {
                "partially instantiated function in assignment"
            } else {
                "implicitly instantiated function in assignment"
            };
            check.version_error(at, Since::Go1_21, what);
        }
        if let Type::Signature(sig) = check.store.types.get(generic) {
            let sig = check.store.types.signature(sig);
            let plain = check.store.types.push_signature(Signature {
                recv: None,
                tparams: gotypes::List::EMPTY,
                rparams: gotypes::List::EMPTY,
                scope: None,
                ..sig
            });
            params.push(plain);
        }
        args.push(Argument {
            typ: target.sig,
            kind: ArgumentKind::Value,
        });
    }
    let tparams = type_params(check.store, generic);
    let tparams = tparams.of(&check.store.types.pools().types).to_vec();
    let given: Vec<Option<TypeId>> = targs.iter().copied().map(Some).collect();
    let call = Inference {
        tparams: &tparams,
        extra: &[],
        targs: &given,
        args: &args,
    };
    let (renamed, found) = inferred(check, &call, &mut params)?;
    match found {
        Ok(targs) => Some(targs),
        Err(why) => {
            let desc = target.map_or_else(String::new, |target| target.desc.text(check));
            // Go writes the target as a name where `x` starts.
            let place = if let Uninferred::Mismatch { .. } = why {
                let start = span_of(check, x).start;
                let len = u32::try_from(desc.len()).unwrap_or(0);
                Span {
                    end: start.plus(len),
                    ..Span::at(start)
                }
            } else {
                Span::at(pos)
            };
            if let Some(msg) = uninferred_text(check, &why, &renamed, &desc, true) {
                error(check, place, Code::CannotInferTypeArgs, msg);
            }
            None
        }
    }
}

/// A call of a generic function as inference takes it.
pub struct Inference<'a> {
    /// The type parameters of the function, which are renamed in the
    /// parameters.
    pub tparams: &'a [TypeId],
    /// The type parameters of generic functions among the arguments,
    /// renamed already.
    pub extra: &'a [TypeId],
    /// The type arguments that are given, for the first of all the
    /// type parameters.
    pub targs: &'a [Option<TypeId>],
    /// The arguments.
    pub args: &'a [Argument],
}

/// All the type parameters of a call after the renaming, and the type
/// arguments found for them or why none were.
type Found = (Vec<TypeId>, Result<Vec<TypeId>, Uninferred>);

/// The type arguments of `call` with the parameters `params`, after
/// the type parameters of the function are renamed there as Go's
/// `renameTParams` does, or why none were found, with all the type
/// parameters as they are after the renaming. None where Go panics,
/// which sticks the checker.
pub fn inferred(
    check: &mut Checker<'_>,
    call: &Inference<'_>,
    params: &mut [TypeId],
) -> Option<Found> {
    let Some(ctxt) = check.store.instances.checker() else {
        check.decline(Unchecked::Full);
        return None;
    };
    let Some(mut renamed) = rename_tparams(check.store, ctxt, call.tparams, params) else {
        check.store.types.stick();
        return None;
    };
    renamed.extend_from_slice(call.extra);
    let asked = Call {
        tparams: &renamed,
        targs: call.targs,
        params,
        args: call.args,
        interfaces: check.env.lang.allows(Since::Go1_21),
    };
    let Some(found) = infer(check.store, Some(ctxt), &asked) else {
        check.store.types.stick();
        return None;
    };
    Some((renamed, found))
}

/// What Go says of the failed inference `why` about `tparams`:
/// `desc` is the expression of an argument that does not fit, and
/// `reverse` says whether the call goes the other way round. None
/// where Go says nothing.
pub fn uninferred_text(
    check: &Checker<'_>,
    why: &Uninferred,
    tparams: &[TypeId],
    desc: &str,
    reverse: bool,
) -> Option<String> {
    let declared;
    let detail = if let Uninferred::Unknown { tparam } = *why {
        let pos = if let Type::TypeParam(param) = check.store.types.get(tparam)
            && let Some(obj) = check.store.objects.get(param.obj)
        {
            obj.pos
        } else {
            Pos::NONE
        };
        declared = check.files.position(pos);
        declared.as_str()
    } else {
        desc
    };
    let wording = Wording {
        qualifier: check.qualifier(),
        tparams,
        detail,
        reverse,
    };
    why.text(check.store, &wording)
}

/// The instance of the generic function type `generic` with the type
/// arguments `targs`, as the expression `expr` writes it: Go's
/// `instantiateSignature`. Whether each type argument satisfies its
/// constraint is checked when every declaration is done.
pub fn instantiate_signature(
    check: &mut Checker<'_>,
    expr: Option<ExprId>,
    generic: TypeId,
    targs: &[TypeId],
    written: Written<'_>,
) -> TypeId {
    let Some(made) = make_instance(check, written.pos, (generic, targs)) else {
        return Basic::Invalid.id();
    };
    let targs = append(&mut check.store.types.pools_mut().types, targs);
    // Go panics where the expression has no name to note it at, but
    // a generic function in parentheses is reported before.
    let named = expr.map(|expr| instantiated(check, expr));
    if let Some(x) = named
        && let Some(name) = generic_name(check, x)
    {
        let typ = noted_type(check, x, made);
        if let Some(info) = check.found() {
            info.record_instance(name, Instantiation { targs, typ });
        }
    }
    let inst = SigInstance {
        pos: written.pos,
        index: written.ix.map(|ix| ix.e),
        generic,
        targs,
    };
    let action = Delayed::Signature {
        file: check.env.file,
        inst,
    };
    later(check, action);
    made
}

/// The type that Go's `recordInstance` notes for the instance `made`
/// of what `x` names: of a method the function with the receiver that
/// the selection dropped, which for a method expression is its first
/// parameter (go.dev/issue/79657).
fn noted_type(check: &mut Checker<'_>, x: ExprId, made: TypeId) -> TypeId {
    let Built::Selector(selector) = kind(x) else {
        return made;
    };
    let Some(selection) = check.found().and_then(|info| info.selection(selector)) else {
        return made;
    };
    let (method, obj) = (selection.kind, selection.obj);
    let store = &mut *check.store;
    let Type::Signature(at) = store.types.get(made) else {
        return made;
    };
    let signature = store.types.signature(at);
    let changed = match method {
        SelectionKind::FieldVal => return made,
        SelectionKind::MethodVal => {
            let old = store.objects.get(obj).and_then(|obj| obj.typ);
            let recv = old.and_then(|old| {
                let Type::Signature(old) = store.types.get(old) else {
                    return None;
                };
                store.types.signature(old).recv
            });
            Signature { recv, ..signature }
        }
        SelectionKind::MethodExpr => {
            let vars = store.types.vars(signature.params);
            let Some((&recv, rest)) = vars.split_first() else {
                return made;
            };
            let rest = rest.to_vec();
            let params = store.types.tuple(&rest);
            Signature {
                recv: Some(recv),
                params,
                ..signature
            }
        }
    };
    store.types.push_signature(changed)
}

/// What an expression that instantiates a generic function names it
/// by: what an index expression indexes, and else the expression.
fn instantiated(check: &Checker<'_>, expr: ExprId) -> ExprId {
    Indexed::of(check.tree(), expr).map_or(expr, |ix| ix.x)
}
