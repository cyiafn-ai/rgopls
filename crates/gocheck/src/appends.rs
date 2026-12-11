//! `append`: its case of Go's `builtin` and `sliceElem` of
//! `builtins.go`.

use gotypes::{Basic, Info, Type, TypeId};

use crate::arguments::{Params, arguments};
use crate::assign::assignable_to;
use crate::builtins::{Made, Site, record_made, under_of_plain};
use crate::checker::Checker;
use crate::code::Code;
use crate::operand::{Mode, Operand, operand_text};
use crate::report::{error, span_of};

/// `append(s, x...)`. The result has the type of `s`.
pub fn append(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    let Some(elem) = slice_elem(check, x) else {
        return false;
    };
    let typ = x.typ;
    let bytes = match &*call.args {
        [_, y] if call.call.ellipsis.is_valid() => string_into_bytes(check, x, y),
        _ => None,
    };
    let params = if let Some(y) = bytes {
        vec![typ, y]
    } else {
        let slice = check.store.types.push(Type::Slice(elem));
        let params = Params {
            types: vec![typ, slice],
            variadic: true,
        };
        arguments(check, (call.call, call.e), &params, &mut call.args);
        params.types
    };
    let made = Made {
        result: Some(typ),
        params: &params,
        variadic: true,
    };
    record_made(check, call.call.fun, made);
    x.mode = Mode::Value;
    true
}

/// The type of the elements of the slice `x`, or none after the
/// error that `x` is no slice: Go's `sliceElem`.
fn slice_elem(check: &mut Checker<'_>, x: &Operand) -> Option<TypeId> {
    if let Some(Type::Slice(elem)) = under_of_plain(check, x.typ) {
        return Some(elem);
    }
    let have = if x.is_nil() {
        "untyped nil".to_owned()
    } else {
        operand_text(check, x)
    };
    let msg = format!("invalid append: argument must be a slice; have {have}");
    error(check, span_of(check, x), Code::InvalidAppend, msg);
    None
}

/// The type of `y` in `append(x, y...)` where `x` can be a `[]byte`
/// and `y` is a string: Go's special case, which takes the bytes of
/// the string. None where it is not that case: a `[]byte` as `y`
/// goes the usual way.
fn string_into_bytes(check: &mut Checker<'_>, x: &Operand, y: &Operand) -> Option<TypeId> {
    let bytes = check.store.types.push(Type::Slice(Basic::Byte.id()));
    assignable_to(check, x, bytes, false).ok()?;
    let Type::Basic(basic) = under_of_plain(check, y.typ)? else {
        return None;
    };
    basic.info().any(Info::STRING).then_some(y.typ)
}
