//! Assigning a value to a type: Go's `assignableTo` of `operand.go`
//! and `assignment`, `initConst` and `initVar` of `assignments.go`.

use gotypes::{
    Basic, ChanDir, ObjId, Store, Type, TypeId, default_type, has_name, is_type_param, is_typed,
    is_valid, resolve_under, resolved_under, settled, unalias, unmet_cause,
};

use crate::ask::{common_under, identical, is_interface, specific, under, unmet};
use crate::binary::is_plain_interface;
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
use crate::expr::{Aim, Desc, non_generic};
use crate::funcs::{Asker, declare_wanted};
use crate::operand::{Operand, operand_text, type_text};
use crate::report::{error, span_of};
use crate::untyped::{implicit, take};

/// Whether the underlying type `under` is a pointer to an
/// interface: Go's `isInterfacePtr`.
fn is_interface_ptr(check: &mut Checker<'_>, under: TypeId) -> bool {
    let Type::Pointer(base) = check.store.types.get(under) else {
        return false;
    };
    is_interface(check.store, base)
}

/// Why an operand cannot be assigned to a type.
#[derive(Debug)]
pub struct Unassignable {
    /// Go's code for the error.
    pub code: Code,
    /// What the message of the error adds, or nothing.
    pub cause: String,
}

/// Whether the valid operand `x` can be assigned to a variable of
/// the type `target`: Go's `assignableTo`. Anything can be assigned
/// to an invalid type, which an alias can stand for, so that its
/// error stays the only one. A refusal has a cause only with
/// `explain`.
pub fn assignable_to(
    check: &mut Checker<'_>,
    x: &Operand,
    target: TypeId,
    explain: bool,
) -> Result<(), Unassignable> {
    let mut cause = String::new();
    let answer = assignable(check, x, target, explain.then_some(&mut cause));
    answer.map_err(|code| Unassignable { code, cause })
}

/// Go's `assignableTo` with its cause, which is written only where
/// Go writes it: what it held before stays otherwise, and a
/// conversion to the types of a type set shows it.
pub fn assignable(
    check: &mut Checker<'_>,
    x: &Operand,
    target: TypeId,
    mut cause: Option<&mut String>,
) -> Result<(), Code> {
    let store = &mut *check.store;
    let (v, t) = (unalias(store, x.typ), unalias(store, target));
    if !is_valid(store, t) || identical(store, v, t) {
        return Ok(());
    }
    let no = Err(Code::IncompatibleAssign);
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return no;
    };
    let (vp, tp) = (is_type_param(store, v), is_type_param(store, t));
    if !is_typed(store, vu) {
        return if untyped_fits(check, x, t, tp) {
            Ok(())
        } else {
            no
        };
    }
    // Go compares the two before it asks for their names, and the
    // comparison of two interfaces computes their type sets.
    let unnamed = !has_name(store, v) || !has_name(store, t);
    if identical(store, vu, tu) && unnamed && !vp && !tp {
        return Ok(());
    }
    let interface = |store: &Store, typ| matches!(store.types.get(typ), Type::Interface(_));
    if (interface(check.store, tu) && !tp) || is_interface_ptr(check, tu) {
        let implemented = implements(check, (v, t), vp, cause.as_deref_mut());
        if implemented || !vp {
            return if implemented {
                Ok(())
            } else {
                Err(Code::InvalidIfaceAssign)
            };
        }
    }
    if interface(check.store, vu) && !vp {
        declare_wanted(check, (t, v), Asker::Implements { cause: false });
        if unmet(check.store, t, v, false).is_none() {
            if let Some(cause) = cause {
                "need type assertion".clone_into(cause);
            }
            return no;
        }
    }
    // A channel that sends and receives can become one that does
    // less, unless both types have names.
    if let (Type::Chan(from), Type::Chan(to)) =
        (check.store.types.get(vu), check.store.types.get(tu))
        && from.dir == ChanDir::SendRecv
        && identical(check.store, from.elem, to.elem)
    {
        return if unnamed {
            Ok(())
        } else {
            Err(Code::InvalidChanAssign)
        };
    }
    if tp && !has_name(check.store, v) {
        return each_term(check, x, (t, target), false, cause);
    }
    if vp && !has_name(check.store, t) {
        return each_term(check, x, (v, target), true, cause);
    }
    no
}

/// Whether the type `v` implements the interface `t`, with Go's
/// cause in `cause` if not. A type parameter (`param`) that does not
/// may still be assigned by the types of its type set, so it leaves
/// no cause.
fn implements(
    check: &mut Checker<'_>,
    (v, t): (TypeId, TypeId),
    param: bool,
    cause: Option<&mut String>,
) -> bool {
    declare_wanted(
        check,
        (v, t),
        Asker::Implements {
            cause: cause.is_some(),
        },
    );
    let Some(lacking) = unmet(check.store, v, t, false) else {
        return true;
    };
    if let Some(cause) = cause {
        let qualifier = check.qualifier();
        let found = settled(check.store, |store| {
            unmet_cause(store, (v, t), &lacking, false, qualifier)
        });
        *cause = found.filter(|_| !param).unwrap_or_default();
    }
    false
}

/// Whether the untyped operand `x` can have the type `t`: of a type
/// parameter (`param`), each type of its type set, of which there
/// must be one.
fn untyped_fits(check: &mut Checker<'_>, x: &Operand, t: TypeId, param: bool) -> bool {
    if !param {
        return implicit(check, x, t).is_ok();
    }
    let terms = specific(check.store, t).unwrap_or_default();
    !terms.is_empty()
        && terms
            .iter()
            .all(|term| implicit(check, x, term.typ).is_ok())
}

/// Puts `msg` before what the cause `cause` holds, on a line of its
/// own: the `errorf` of Go's `assignableTo` and `convertibleTo`.
pub fn explain_with(cause: &mut String, mut msg: String) {
    if !cause.is_empty() {
        msg.push_str("\n\t");
        msg.push_str(cause);
    }
    *cause = msg;
}

/// Whether the operand `x` can be assigned to each type of the type
/// set of the type parameter `param` that it goes to, or with `from`
/// a value of each type of the type set of its own type `param` to
/// the type `target`: the two last rules of Go's `assignableTo`. A
/// type set without specific types has no such type.
fn each_term(
    check: &mut Checker<'_>,
    x: &Operand,
    (param, target): (TypeId, TypeId),
    from: bool,
    mut cause: Option<&mut String>,
) -> Result<(), Code> {
    let terms = specific(check.store, param).unwrap_or_default();
    if terms.is_empty() {
        return Err(Code::IncompatibleAssign);
    }
    for term in terms {
        let refusal = if from {
            let mut value = x.clone();
            value.typ = term.typ;
            assignable(check, &value, target, cause.as_deref_mut())
        } else {
            assignable(check, x, term.typ, cause.as_deref_mut())
        };
        let Err(code) = refusal else {
            continue;
        };
        if let Some(cause) = cause {
            let [typ, param] = [term.typ, param].map(|typ| type_text(check, typ));
            let msg = if from {
                let target = type_text(check, target);
                format!("cannot assign {typ} (in {param}) to {target}")
            } else {
                let value = type_text(check, x.typ);
                format!("cannot assign {value} to {typ} (in {param})")
            };
            explain_with(cause, msg);
        }
        return Err(code);
    }
    Ok(())
}

/// Asks what is under the type `typ` that a value goes to, as Go's
/// `newTarget` does, where the value is no generic function and
/// nothing comes of the answer. The question stays, because a
/// declared type keeps from it what it stands for: a type that is
/// later found to be inside itself is invalid only if nothing asked
/// before.
pub fn ask_target(check: &mut Checker<'_>, typ: TypeId) {
    if is_type_param(check.store, typ) {
        // Go asks what the types of the type set share.
        common_under(check.store, typ);
    } else {
        settled(check.store, |store| resolve_under(store, typ));
    }
}

/// What a value goes to that has the type `typ` and is described by
/// `desc`, after [`ask_target`]. None where no function type can be
/// under the type, so that most values take the common path.
pub fn aim_at<'a>(check: &mut Checker<'_>, typ: TypeId, desc: Desc<'a>) -> Option<Aim<'a>> {
    ask_target(check, typ);
    let named = matches!(
        check.store.types.get(typ),
        Type::Signature(_) | Type::Named(_) | Type::Alias(_) | Type::TypeParam(_)
    );
    named.then_some(Aim { typ, desc })
}

/// The function type under the type `typ` that a value goes to, from
/// which the type arguments of a generic function are inferred: Go's
/// `newTarget`, with the question of [`ask_target`].
pub fn new_target(check: &mut Checker<'_>, typ: TypeId) -> Option<TypeId> {
    if let Type::Signature(_) = check.store.types.get(typ) {
        return Some(typ);
    }
    let under = if is_type_param(check.store, typ) {
        // Go asks what the types of the type set share.
        common_under(check.store, typ)
    } else if matches!(check.store.types.get(typ), Type::Named(_) | Type::Alias(_)) {
        settled(check.store, |store| {
            resolved_under(store, typ).or_else(|| gotypes::under(store, typ))
        })
    } else {
        return None;
    };
    under.filter(|&under| matches!(check.store.types.get(under), Type::Signature(_)))
}

/// Checks that the operand `x` can be assigned to a variable of the
/// type `target` and gives an untyped operand its type: Go's
/// `assignment`. `context` says in the error what is assigned.
///
/// An untyped operand that goes into an interface, or nowhere (no
/// target, as an argument of `print` or `new`), gets its default
/// type, and untyped nil cannot go nowhere. Nothing is said of an
/// invalid operand, and every caller gives a value: none is a type, a
/// built-in function or the result of a call without one.
pub fn assignment(check: &mut Checker<'_>, x: &mut Operand, target: Option<TypeId>, context: &str) {
    if !x.is_valid() {
        return;
    }
    if !is_typed(check.store, x.typ) {
        if target.is_none() && x.typ == Basic::UntypedNil.id() {
            let msg = format!("use of untyped nil in {context}");
            error(check, span_of(check, x), Code::UntypedNilUse, msg);
            x.invalidate();
            return;
        }
        let aim = match target {
            Some(target) if !is_plain_interface(check, target) => target,
            Some(_) | None => default_type(check.store, x.typ),
        };
        match implicit(check, x, aim) {
            Ok((typ, val)) => take(check, x, typ, val),
            Err(code) => {
                let (code, how) = if code == Code::TruncatedFloat {
                    (code, " (truncated)")
                } else if code == Code::NumericOverflow {
                    (code, " (overflows)")
                } else {
                    (Code::IncompatibleAssign, "")
                };
                let msg = format!(
                    "cannot use {} as {} value in {context}{how}",
                    operand_text(check, x),
                    type_text(check, aim)
                );
                error(check, span_of(check, x), code, msg);
                x.invalidate();
                return;
            }
        }
    }
    // A generic function goes only where its type arguments can be
    // inferred from the type it goes to.
    let aim = target.and_then(|typ| aim_at(check, typ, Desc::Text(&context)));
    non_generic(check, aim.as_ref(), x);
    let (Some(target), true) = (target, x.is_valid()) else {
        return;
    };
    if let Err(Unassignable { code, cause }) = assignable_to(check, x, target, true) {
        let colon = if cause.is_empty() { "" } else { ": " };
        let msg = format!(
            "cannot use {} as {} value in {context}{colon}{cause}",
            operand_text(check, x),
            type_text(check, target)
        );
        error(check, span_of(check, x), code, msg);
        x.invalidate();
    }
}

/// Gives the constant `obj` the value of the operand `x`, and its
/// type if none is declared: Go's `initConst`.
pub fn init_const(check: &mut Checker<'_>, obj: ObjId, x: &mut Operand) {
    let declared = type_of(check, obj);
    let invalid = Basic::Invalid.id();
    let valid = |typ| is_valid(check.store, typ);
    let usable = x.is_valid() && valid(x.typ) && declared.is_none_or(valid);
    if usable && !x.is_const() {
        let msg = format!("{} is not constant", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidConstInit, msg);
    }
    if !usable || !x.is_const() {
        if declared.is_none() {
            set_type(check, obj, invalid);
        }
        return;
    }
    let typ = declared.unwrap_or(x.typ);
    set_type(check, obj, typ);
    assignment(check, x, Some(typ), "constant declaration");
    if x.is_valid() {
        check.store.objects.set_value(obj, x.val.clone());
    }
}

/// Checks that the variable `lhs` can start as the operand `x`, and
/// gives it the type of `x` if none is declared: Go's `initVar`.
/// `context` says in the error what is assigned.
///
/// The operand is invalid afterwards where it or a type is invalid,
/// which a second variable of the value asks. After `use of untyped
/// nil` Go makes it invalid too, and nothing can ask: a value that
/// two variables share is never nil.
pub fn init_var(check: &mut Checker<'_>, lhs: ObjId, x: &mut Operand, context: &str) {
    let declared = type_of(check, lhs);
    let invalid = Basic::Invalid.id();
    let valid = |typ| is_valid(check.store, typ);
    if !x.is_valid() || !valid(x.typ) || !declared.is_none_or(valid) {
        if declared.is_none() {
            set_type(check, lhs, invalid);
        }
        x.invalidate();
        return;
    }
    let typ = declared.unwrap_or_else(|| default_type(check.store, x.typ));
    if declared.is_none() && x.is_nil() {
        let msg = format!("use of untyped nil in {context}");
        error(check, span_of(check, x), Code::UntypedNilUse, msg);
        set_type(check, lhs, invalid);
        return;
    }
    set_type(check, lhs, typ);
    assignment(check, x, Some(typ), context);
}
