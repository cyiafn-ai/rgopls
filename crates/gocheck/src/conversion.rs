//! Conversions: Go's `conversion` and `convertibleTo` of
//! `conversions.go`.

use goconstant::{make_string, uint64_val};
use gotypes::{Info, Type, TypeId, all_basic, default_type, is_basic, is_typed, under};

use crate::assign::assignable_to;
use crate::binary::is_plain_interface;
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::representable_const;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span_of};
use crate::untyped::update_expr_type;

/// The largest code point.
const MAX_RUNE: u64 = 0x10_FFFF;

/// Makes the constant `x` a value of the type `target` and says
/// whether it could: the `constConvertibleTo` of Go's `conversion`.
/// An integer becomes the string of its code point. A number
/// outside the range of an integer type stays behind as a whole
/// number, which the error shows.
fn const_converted(check: &Checker<'_>, x: &mut Operand, target: TypeId) -> bool {
    let store = &*check.store;
    let Some(Type::Basic(basic)) = under(store, target).map(|under| store.types.get(under)) else {
        return false;
    };
    match representable_const(check, &x.val, basic) {
        Ok(val) => {
            x.val = val;
            return true;
        }
        Err(Some(whole)) => x.val = whole,
        Err(None) => {}
    }
    if !is_basic(store, x.typ, Info::INTEGER) || !basic.info().any(Info::STRING) {
        return false;
    }
    let point = uint64_val(&x.val).ok();
    let point = point.filter(|&(point, exact)| exact && point <= MAX_RUNE);
    let point = point.and_then(|(point, _)| u32::try_from(point).ok());
    let rune = point
        .and_then(char::from_u32)
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    x.val = make_string(rune.encode_utf8(&mut [0; 4]).as_bytes());
    true
}

/// Whether a value of the type of `x` that is no constant can be
/// converted to the type `target`: Go's `convertibleTo`. A
/// refusal may come with a cause.
///
/// Two of Go's rules are left out, because they need a declared
/// type: types that differ and have one underlying type, and
/// pointers to such types. Without one, such types are identical.
fn convertible_to(check: &Checker<'_>, x: &Operand, target: TypeId) -> Result<(), String> {
    let cause = match assignable_to(check, x, target, true) {
        Ok(()) => return Ok(()),
        Err(refusal) => refusal.cause,
    };
    let store = &*check.store;
    let both = |info| is_basic(store, x.typ, info) && is_basic(store, target, info);
    let to_string = is_basic(store, x.typ, Info::INTEGER) && is_basic(store, target, Info::STRING);
    if both(Info::INTEGER.or(Info::FLOAT)) || both(Info::COMPLEX) || to_string {
        Ok(())
    } else {
        Err(cause)
    }
}

/// Converts the operand `x` to the type `target`: Go's
/// `conversion`.
///
/// A constant converted to a type of constants stays a constant.
/// An untyped operand gets its final type here: the type it is
/// converted to, or its default type where that one is an
/// interface or it is nil.
pub fn conversion(check: &mut Checker<'_>, x: &mut Operand, target: TypeId) {
    let constant = x.is_const();
    let to_const_type = is_basic(check.store, target, Info::CONST_TYPE);
    let integer = is_basic(check.store, x.typ, Info::INTEGER);
    let refused = if constant && to_const_type {
        if const_converted(check, x, target) {
            None
        } else if integer && is_basic(check.store, target, Info::INTEGER) {
            let msg = format!("constant {} overflows {}", x.val, type_text(check, target));
            error(check, span_of(check, x), Code::InvalidConversion, msg);
            x.invalidate();
            return;
        } else {
            Some(String::new())
        }
    } else {
        let refused = convertible_to(check, x, target).err();
        if refused.is_none() {
            x.mode = Mode::Value;
        }
        refused
    };
    if let Some(cause) = refused {
        let colon = if cause.is_empty() { "" } else { ": " };
        let msg = format!(
            "cannot convert {} to type {}{colon}{cause}",
            operand_text(check, x),
            type_text(check, target)
        );
        error(check, span_of(check, x), Code::InvalidConversion, msg);
        x.invalidate();
        return;
    }
    if !is_typed(check.store, x.typ) {
        let defaults =
            is_plain_interface(check, target) || (constant && !to_const_type) || x.is_nil();
        let last = if defaults {
            default_type(check.store, x.typ)
        } else if x.is_const() && integer && all_basic(check.store, target, Info::STRING) {
            x.typ
        } else {
            target
        };
        if let Some(expr) = x.expr {
            update_expr_type(check, expr, last, true);
        }
    }
    x.typ = target;
}
