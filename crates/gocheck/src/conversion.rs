//! Conversions: Go's `conversion` and `convertibleTo` of
//! `conversions.go`.

use goconstant::{make_string, uint64_val};
use gotypes::{
    Basic, Info, Store, Type, TypeId, all_basic, default_type, identical, identical_ignore_tags,
    is_basic, is_typed, unalias, under,
};

use crate::assign::assignable_to;
use crate::binary::is_plain_interface;
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::representable_const;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span_of};
use crate::untyped::update_expr_type;
use crate::version::Since;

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

/// Whether the type `typ` is a slice of bytes or of runes: Go's
/// `isBytesOrRunes`.
fn is_bytes_or_runes(store: &Store, typ: TypeId) -> bool {
    let Type::Slice(elem) = store.types.get(typ) else {
        return false;
    };
    let elem = under(store, elem).map(|elem| store.types.get(elem));
    matches!(elem, Some(Type::Basic(basic)) if matches!(basic.kind(), Basic::Uint8 | Basic::Int32))
}

/// Whether a slice of `elem` converts to the type under `tu`, an
/// array of that or a pointer to one, and the cause if the Go version
/// of the file does not have the conversion yet. None for another
/// type.
fn slice_to_array(check: &Checker<'_>, elem: TypeId, tu: TypeId) -> Option<Result<(), String>> {
    let store = &*check.store;
    let node = store.types.get(tu);
    let (array, since, what) = if let Type::Array(array) = node {
        (array, Since::Go1_20, "array")
    } else if let Type::Pointer(base) = node
        && let Some(Type::Array(array)) = under(store, base).map(|base| store.types.get(base))
    {
        (array, Since::Go1_17, "array pointer")
    } else {
        return None;
    };
    if !identical(store, elem, array.elem) {
        return None;
    }
    Some(if check.env.lang.allows(since) {
        Ok(())
    } else {
        let since = since.name();
        Err(format!(
            "conversion of slice to {what} requires {since} or later"
        ))
    })
}

/// Whether a value of the type of `x` that is no constant can be
/// converted to the type `target`: Go's `convertibleTo`. A
/// refusal may come with a cause.
fn convertible_to(check: &mut Checker<'_>, x: &Operand, target: TypeId) -> Result<(), String> {
    let cause = match assignable_to(check, x, target, true) {
        Ok(()) => return Ok(()),
        Err(refusal) => refusal.cause,
    };
    let store = &*check.store;
    let (v, t) = (unalias(store, x.typ), unalias(store, target));
    let (Some(vu), Some(tu)) = (under(store, v), under(store, t)) else {
        return Err(cause);
    };
    let same_under = |v, t| match (under(store, v), under(store, t)) {
        (Some(vu), Some(tu)) => identical_ignore_tags(store, vu, tu),
        _ => false,
    };
    if identical_ignore_tags(store, vu, tu) {
        return Ok(());
    }
    if let (Type::Pointer(from), Type::Pointer(to)) = (store.types.get(v), store.types.get(t))
        && same_under(from, to)
    {
        return Ok(());
    }
    let both = |info| is_basic(store, vu, info) && is_basic(store, tu, info);
    let string = |typ| is_basic(store, typ, Info::STRING);
    let to_string =
        (is_basic(store, vu, Info::INTEGER) || is_bytes_or_runes(store, vu)) && string(tu);
    let from_string = string(vu) && is_bytes_or_runes(store, tu);
    if both(Info::INTEGER.or(Info::FLOAT)) || both(Info::COMPLEX) || to_string || from_string {
        return Ok(());
    }
    // Package `unsafe`: a pointer or a `uintptr` becomes an
    // `unsafe.Pointer`, and the other way round.
    let is = |typ, basic| store.types.get(typ) == Type::Basic(basic);
    let reaches = |typ| matches!(store.types.get(typ), Type::Pointer(_)) || is(typ, Basic::Uintptr);
    let unsafe_pointer = |typ| is(typ, Basic::UnsafePointer);
    if (reaches(vu) && unsafe_pointer(tu)) || (unsafe_pointer(vu) && reaches(tu)) {
        return Ok(());
    }
    if let Type::Slice(elem) = store.types.get(vu)
        && let Some(answer) = slice_to_array(check, elem, tu)
    {
        return answer;
    }
    Err(cause)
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
    // Asked of a constant alone: the question makes a declared type
    // keep what is under it, and Go asks no other operand.
    let to_const_type = constant && is_basic(check.store, target, Info::CONST_TYPE);
    let integer = constant && is_basic(check.store, x.typ, Info::INTEGER);
    let refused = if to_const_type {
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
