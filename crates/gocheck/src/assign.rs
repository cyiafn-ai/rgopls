//! Assigning a value to a type: Go's `assignableTo` of `operand.go`
//! and `assignment`, `initConst` and `initVar` of `assignments.go`.

use gotypes::{
    Basic, ChanDir, ObjId, Store, Type, TypeId, default_type, has_name, is_typed, is_valid,
    resolve_under, settled, unalias, unmet_cause,
};

use crate::ask::{identical, is_interface, under, unmet};
use crate::binary::is_plain_interface;
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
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

impl Unassignable {
    /// A refusal with Go's usual code and the cause `cause`.
    const fn because(cause: String) -> Self {
        Self {
            code: Code::IncompatibleAssign,
            cause,
        }
    }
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
    let store = &mut *check.store;
    let (v, t) = (unalias(store, x.typ), unalias(store, target));
    if !is_valid(store, t) || identical(store, v, t) {
        return Ok(());
    }
    let no = Err(Unassignable::because(String::new()));
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return no;
    };
    if !is_typed(store, vu) {
        return implicit(check, x, t).map_or(no, |_| Ok(()));
    }
    // Go compares the two before it asks for their names, and the
    // comparison of two interfaces computes their type sets.
    let unnamed = !has_name(store, v) || !has_name(store, t);
    if identical(store, vu, tu) && unnamed {
        return Ok(());
    }
    let interface = |store: &Store, typ| matches!(store.types.get(typ), Type::Interface(_));
    if interface(check.store, tu) || is_interface_ptr(check, tu) {
        declare_wanted(check, (v, t), Asker::Implements { cause: explain });
        let Some(lacking) = unmet(check.store, v, t, false) else {
            return Ok(());
        };
        let qualifier = check.qualifier();
        let cause = explain.then(|| {
            settled(check.store, |store| {
                unmet_cause(store, (v, t), &lacking, false, qualifier)
            })
        });
        let cause = cause.flatten();
        return Err(Unassignable {
            code: Code::InvalidIfaceAssign,
            cause: cause.unwrap_or_default(),
        });
    }
    if interface(check.store, vu) {
        declare_wanted(check, (t, v), Asker::Implements { cause: false });
        if unmet(check.store, t, v, false).is_none() {
            return Err(Unassignable::because("need type assertion".to_owned()));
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
            Err(Unassignable {
                code: Code::InvalidChanAssign,
                cause: String::new(),
            })
        };
    }
    no
}

/// Asks for what is under the type `typ` that a value goes to: Go's
/// `newTarget`, which looks for a function type there, to infer the
/// type arguments of a generic function from. No function type is
/// built, so nothing comes of the answer. The question stays, because
/// a declared type keeps from it what it stands for: a type that is
/// later found to be inside itself is invalid only if nothing asked
/// before.
pub fn new_target(check: &mut Checker<'_>, typ: TypeId) {
    settled(check.store, |store| resolve_under(store, typ));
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
    let Some(target) = target else {
        return;
    };
    new_target(check, target);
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
