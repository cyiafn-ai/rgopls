//! Conversions: Go's `conversion` and `convertibleTo` of
//! `conversions.go`.

use goconstant::{make_string, uint64_val};
use gotypes::{
    Basic, Info, Store, Type, TypeId, default_type, identical_ignore_tags, is_type_param, is_typed,
    settled, unalias,
};

use crate::ask::{all_basic, identical, is_basic, specific, under};
use crate::assign::{assignable, explain_with};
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
fn const_converted(check: &mut Checker<'_>, x: &mut Operand, target: TypeId) -> bool {
    let under = under(check.store, target);
    let Some(Type::Basic(basic)) = under.map(|under| check.store.types.get(under)) else {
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
    if !is_basic(check.store, x.typ, Info::INTEGER) || !basic.info().any(Info::STRING) {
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
    let elem = gotypes::under(store, elem).map(|elem| store.types.get(elem));
    matches!(elem, Some(Type::Basic(basic)) if matches!(basic.kind(), Basic::Uint8 | Basic::Int32))
}

/// Whether a slice of `elem` converts to the type under `tu`, an
/// array of that or a pointer to one, and the cause if the Go version
/// of the file does not have the conversion yet. None for another
/// type.
fn slice_to_array(check: &mut Checker<'_>, elem: TypeId, tu: TypeId) -> Option<Result<(), String>> {
    let node = check.store.types.get(tu);
    let (array, since, what) = if let Type::Array(array) = node {
        (array, Since::Go1_20, "array")
    } else if let Type::Pointer(base) = node
        && let Some(Type::Array(array)) =
            under(check.store, base).map(|base| check.store.types.get(base))
    {
        (array, Since::Go1_17, "array pointer")
    } else {
        return None;
    };
    if !identical(check.store, elem, array.elem) {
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
/// refusal may leave a cause in `cause`.
fn convertible_to(
    check: &mut Checker<'_>,
    x: &Operand,
    target: TypeId,
    cause: &mut String,
) -> bool {
    if assignable(check, x, target, Some(cause)).is_ok() {
        return true;
    }
    let (v, t) = (unalias(check.store, x.typ), unalias(check.store, target));
    let (Some(vu), Some(tu)) = (under(check.store, v), under(check.store, t)) else {
        return false;
    };
    if settled(check.store, |store| converts(store, (v, t), (vu, tu))) {
        return true;
    }
    if let Type::Slice(elem) = check.store.types.get(vu)
        && let Some(answer) = slice_to_array(check, elem, tu)
    {
        return answer.map_err(|why| *cause = why).is_ok();
    }
    let (from, to) = (term_types(check, v), term_types(check, t));
    if from == [None] && to == [None] {
        return false;
    }
    // A value of each type of the type set of a type parameter must
    // convert, to each type of the type set of one, and a type set
    // without specific types has none.
    let mut value = x.clone();
    for &from in &from {
        value.typ = from.unwrap_or(x.typ);
        for &to in &to {
            if convertible_to(check, &value, to.unwrap_or(target), cause) {
                continue;
            }
            let from = side_text(check, from, (x.typ, v));
            let to = side_text(check, to, (target, t));
            explain_with(cause, format!("cannot convert {from} to type {to}"));
            return false;
        }
        if to.is_empty() {
            return false;
        }
    }
    !from.is_empty()
}

/// The types of the type set of the type parameter `typ`, or none
/// alone for a type that is no type parameter: what a conversion
/// goes through on one side.
fn term_types(check: &mut Checker<'_>, typ: TypeId) -> Vec<Option<TypeId>> {
    specific(check.store, typ).map_or_else(
        || vec![None],
        |terms| terms.iter().map(|term| Some(term.typ)).collect(),
    )
}

/// What a cause says of one side of a conversion: the type `term` of
/// the type set of the type parameter `param`, or the type `whole`
/// that is none.
fn side_text(
    check: &Checker<'_>,
    term: Option<TypeId>,
    (whole, param): (TypeId, TypeId),
) -> String {
    term.map_or_else(
        || type_text(check, whole),
        |term| {
            format!(
                "{} (in {})",
                type_text(check, term),
                type_text(check, param)
            )
        },
    )
}

/// Whether a value of the type `v` converts to the type `t` by a
/// rule of Go's `convertibleTo` that asks only about the types and
/// those under them, `vu` and `tu`.
pub fn converts(store: &Store, (v, t): (TypeId, TypeId), (vu, tu): (TypeId, TypeId)) -> bool {
    let same_under = |v, t| match (gotypes::under(store, v), gotypes::under(store, t)) {
        (Some(vu), Some(tu)) => identical_ignore_tags(store, vu, tu),
        _ => false,
    };
    let param = |typ| is_type_param(store, typ);
    if identical_ignore_tags(store, vu, tu) && !param(v) && !param(t) {
        return true;
    }
    if let (Type::Pointer(from), Type::Pointer(to)) = (store.types.get(v), store.types.get(t))
        && same_under(from, to)
        && !param(from)
        && !param(to)
    {
        return true;
    }
    let is_basic = |typ, info| gotypes::is_basic(store, typ, info);
    let both = |info| is_basic(vu, info) && is_basic(tu, info);
    let string = |typ| is_basic(typ, Info::STRING);
    let to_string = (is_basic(vu, Info::INTEGER) || is_bytes_or_runes(store, vu)) && string(tu);
    let from_string = string(vu) && is_bytes_or_runes(store, tu);
    if both(Info::INTEGER.or(Info::FLOAT)) || both(Info::COMPLEX) || to_string || from_string {
        return true;
    }
    // Package `unsafe`: a pointer or a `uintptr` becomes an
    // `unsafe.Pointer`, and the other way round.
    let is = |typ, basic| store.types.get(typ) == Type::Basic(basic);
    let reaches = |typ| matches!(store.types.get(typ), Type::Pointer(_)) || is(typ, Basic::Uintptr);
    let unsafe_pointer = |typ| is(typ, Basic::UnsafePointer);
    (reaches(vu) && unsafe_pointer(tu)) || (unsafe_pointer(vu) && reaches(tu))
}

/// Why the constant `x` cannot be converted to the type parameter
/// `target`, if it cannot: it must convert to each type of the type
/// set, and one without specific types has none.
fn const_to_param(check: &mut Checker<'_>, x: &Operand, target: TypeId) -> Option<String> {
    let terms = specific(check.store, target).unwrap_or_default();
    if terms.is_empty() {
        let target = type_text(check, target);
        return Some(format!("{target} does not contain specific types"));
    }
    let string = is_basic(check.store, x.typ, Info::STRING);
    let integer = is_basic(check.store, x.typ, Info::INTEGER);
    for term in terms {
        let Some(u) = under(check.store, term.typ) else {
            continue;
        };
        let mut trial = x.clone();
        let bytes = string && settled(check.store, |store| is_bytes_or_runes(store, u));
        if bytes || const_converted(check, &mut trial, u) {
            continue;
        }
        let [u_text, target] = [u, target].map(|typ| type_text(check, typ));
        return Some(if integer && is_basic(check.store, u, Info::INTEGER) {
            format!("constant {} overflows {u_text} (in {target})", x.val)
        } else {
            let x = operand_text(check, x);
            format!("cannot convert {x} to type {u_text} (in {target})")
        });
    }
    None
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
    } else if constant && is_type_param(check.store, target) {
        let refused = const_to_param(check, x, target);
        // A type parameter is no type of constants.
        x.mode = Mode::Value;
        refused
    } else {
        let mut cause = String::new();
        if convertible_to(check, x, target, &mut cause) {
            x.mode = Mode::Value;
            None
        } else {
            Some(cause)
        }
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
