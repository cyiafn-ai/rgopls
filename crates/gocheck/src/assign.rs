//! Assigning a value to a type: Go's `assignableTo` of `operand.go`
//! and `initConst` and `assignment` of `assignments.go`.

use gotypes::{
    Basic, ObjId, Type, TypeId, identical, is_interface, is_typed, unalias, under, unmet,
    unmet_cause,
};

use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
use crate::operand::{Operand, operand_text, type_text};
use crate::report::{error, span_of};
use crate::untyped::{implicit, take};

/// Whether the underlying type `under` is a pointer to an
/// interface: Go's `isInterfacePtr`.
fn is_interface_ptr(check: &Checker<'_>, under: TypeId) -> bool {
    let Type::Pointer(base) = check.store.types.get(under) else {
        return false;
    };
    is_interface(check.store, base)
}

/// Whether the valid operand `x` can be assigned to a variable of
/// the valid type `target`: Go's `assignableTo`. A refusal is what
/// the message of the error adds, which is something only with
/// `explain`.
pub fn assignable_to(
    check: &Checker<'_>,
    x: &Operand,
    target: TypeId,
    explain: bool,
) -> Result<(), String> {
    let store = &*check.store;
    let (v, t) = (unalias(store, x.typ), unalias(store, target));
    if identical(store, v, t) {
        return Ok(());
    }
    let no = Err(String::new());
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return no;
    };
    if !is_typed(store, vu) {
        return implicit(check, x, t).map_or(no, |_| Ok(()));
    }
    let interface = |typ| matches!(store.types.get(typ), Type::Interface(_));
    if interface(tu) || is_interface_ptr(check, tu) {
        let Some(lacking) = unmet(store, v, t, false) else {
            return Ok(());
        };
        let cause = explain
            .then(|| unmet_cause(store, (v, t), &lacking, false, check.qualifier()))
            .flatten();
        return Err(cause.unwrap_or_default());
    }
    if interface(vu) && unmet(store, t, v, false).is_none() {
        return Err("need type assertion".to_owned());
    }
    no
}

/// Checks that the constant `x` can be a value of the type
/// `target` and gives it that type: Go's `assignment`, as far as
/// a constant declaration needs it. Both types are basic there, so
/// a refusal has no cause.
fn assignment(check: &mut Checker<'_>, x: &mut Operand, target: TypeId) {
    let context = "constant declaration";
    if !is_typed(check.store, x.typ) {
        match implicit(check, x, target) {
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
                    type_text(check, target)
                );
                error(check, span_of(check, x), code, msg);
                x.invalidate();
                return;
            }
        }
    }
    if assignable_to(check, x, target, false).is_err() {
        let msg = format!(
            "cannot use {} as {} value in {context}",
            operand_text(check, x),
            type_text(check, target)
        );
        error(check, span_of(check, x), Code::IncompatibleAssign, msg);
        x.invalidate();
    }
}

/// Gives the constant `obj` the value of the operand `x`, and its
/// type if none is declared: Go's `initConst`.
pub fn init_const(check: &mut Checker<'_>, obj: ObjId, x: &mut Operand) {
    let declared = type_of(check, obj);
    let invalid = Basic::Invalid.id();
    let usable = x.is_valid() && x.typ != invalid && declared != Some(invalid);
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
    assignment(check, x, typ);
    if x.is_valid() {
        check.store.objects.set_value(obj, x.val.clone());
    }
}
