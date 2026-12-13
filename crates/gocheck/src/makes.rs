//! The built-in functions that make or fill: `make`, `new` and
//! `copy` of Go's `builtin` of `builtins.go`.

use gotypes::{Basic, Info, Type, TypeId, is_typed, is_valid};

use crate::ask::{all_basic, identical};
use crate::assign::{assignable_to, assignment};
use crate::builtins::{INVALID_ARG, Site, record_builtin, under_of_plain};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::{INVALID_OP, Wanted, exclude, expr_or_type};
use crate::index::{Index, index};
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of};
use crate::typexpr::{valid_var_type, var_type};
use crate::version::Since;

/// `make(T, n)` and `make(T, n, m)`, whose arguments are not checked
/// yet.
pub fn make(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let [arg0, sizes @ ..] = call.written else {
        return false;
    };
    let typ = var_type(check, *arg0);
    if !is_valid(check.store, typ) {
        return false;
    }
    let least = match under_of_plain(check, typ) {
        Some(Type::Slice(_)) => 2,
        Some(Type::Map(_) | Type::Chan(_)) => 1,
        Some(_) => {
            let msg = format!(
                "{INVALID_ARG}cannot make {}: type must be slice, map, or channel",
                expr_text(check, Some(*arg0))
            );
            error(check, span(check, *arg0), Code::InvalidMake, msg);
            return false;
        }
        None => return false,
    };
    let found = call.written.len();
    if found < least || least + 1 < found {
        let msg = format!(
            "{INVALID_OP}{} expects {least} or {} arguments; found {found}",
            expr_text(check, Some(call.e)),
            least + 1
        );
        error(check, span(check, call.e), Code::WrongArgCount, msg);
        return false;
    }
    let mut types = vec![typ];
    let mut known = Vec::with_capacity(2);
    for &size in sizes {
        let checked = index(check, size, -1);
        types.push(checked.typ());
        if let Index::Constant(_, at) = checked {
            known.push(at);
        }
    }
    if let ([len, cap], Some(&length)) = (known.as_slice(), sizes.first())
        && len > cap
    {
        let msg = format!("{INVALID_ARG}length and capacity swapped");
        error(check, span(check, length), Code::SwappedMakeArgs, msg);
    }
    x.mode = Mode::Value;
    x.typ = typ;
    record_builtin(check, call.call.fun, Some(typ), &types);
    true
}

/// `new(T)` and `new(x)`, whose argument is not checked yet.
pub fn new(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let [arg] = call.written else {
        return false;
    };
    expr_or_type(check, x, *arg, false);
    exclude(check, x, Wanted::ValueOrType);
    match x.mode {
        Mode::Invalid => return false,
        Mode::TypeExpr => valid_var_type(check, *arg, x.typ),
        Mode::NoValue
        | Mode::Builtin
        | Mode::Constant
        | Mode::Variable
        | Mode::MapIndex
        | Mode::Value
        | Mode::NilValue
        | Mode::CommaOk
        | Mode::CommaErr
        | Mode::CgoFunc => {
            if !is_typed(check.store, x.typ) {
                assignment(check, x, None, "argument to new");
                if !x.is_valid() {
                    return false;
                }
            }
            let what = format!("new({})", expr_text(check, Some(*arg)));
            check.verify_version(span(check, call.call.fun), Since::Go1_26, &what);
        }
    }
    let base = x.typ;
    x.mode = Mode::Value;
    x.typ = check.store.types.push(Type::Pointer(base));
    record_builtin(check, call.call.fun, Some(x.typ), &[base]);
    true
}

/// `copy(dst, src)`.
pub fn copy(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let Some(y) = call.args.get(1) else {
        return false;
    };
    let Some(into) = slice_elem(check, x) else {
        return false;
    };
    let bytes = check.store.types.push(Type::Slice(Basic::Byte.id()));
    let special = assignable_to(check, x, bytes, false).is_ok()
        && match under_of_plain(check, y.typ) {
            Some(Type::Slice(elem)) => identical(check.store, elem, Basic::Byte.id()),
            Some(Type::Basic(basic)) => basic.info().any(Info::STRING),
            Some(_) | None => false,
        };
    if !special {
        let from = if all_basic(check.store, y.typ, Info::STRING) {
            elem_of(check, y).unwrap_or(Basic::Byte.id())
        } else {
            let Some(from) = slice_elem(check, y) else {
                return false;
            };
            from
        };
        if !identical(check.store, into, from) {
            let msg = format!(
                "invalid copy: arguments {} and {} have different element types {} and {}",
                operand_text(check, x),
                operand_text(check, y),
                type_text(check, into),
                type_text(check, from)
            );
            error(check, span_of(check, x), Code::InvalidCopy, msg);
            return false;
        }
    }
    record_builtin(check, call.call.fun, Some(Basic::Int.id()), &[x.typ, y.typ]);
    x.mode = Mode::Value;
    x.typ = Basic::Int.id();
    true
}

/// The element type of the slice that `x` is, if it is one.
fn elem_of(check: &mut Checker<'_>, x: &Operand) -> Option<TypeId> {
    match under_of_plain(check, x.typ) {
        Some(Type::Slice(elem)) => Some(elem),
        Some(_) | None => None,
    }
}

/// The element type of the slice that `x` is, and Go's error for
/// what is none: Go's `sliceElem`.
fn slice_elem(check: &mut Checker<'_>, x: &Operand) -> Option<TypeId> {
    let elem = elem_of(check, x);
    if elem.is_none() {
        let have = if x.is_nil() {
            "untyped nil".to_owned()
        } else {
            operand_text(check, x)
        };
        let msg = format!("invalid copy: argument must be a slice; have {have}");
        error(check, span_of(check, x), Code::InvalidCopy, msg);
    }
    elem
}
