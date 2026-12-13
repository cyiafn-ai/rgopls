//! The built-in functions that make or fill: `make`, `new` and
//! `copy` of Go's `builtin` of `builtins.go`.

use gotypes::{Basic, Info, NoCommon, Type, is_typed, is_valid};

use crate::appends::{bytes_from, slice_elem};
use crate::ask::{all_basic, common_under_if, identical};
use crate::assign::assignment;
use crate::builtins::{INVALID_ARG, Site, record_builtin};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::{INVALID_OP, Wanted, exclude, expr_or_type};
use crate::index::{Index, index};
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of};
use crate::typexpr::{valid_var_type, var_type};
use crate::version::Since;

/// Whether `make` makes a value of a type with `under` under it.
const fn makes(under: Type) -> bool {
    matches!(under, Type::Slice(_) | Type::Map(_) | Type::Chan(_))
}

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
    let least = match common_under_if(check.store, typ, makes) {
        Ok(under) if matches!(check.store.types.get(under), Type::Slice(_)) => 2,
        Ok(_) => 1,
        Err(none) => {
            let why = if matches!(none, NoCommon::Unfit(_)) {
                "type must be slice, map, or channel".to_owned()
            } else {
                none.text(check.store, check.qualifier())
            };
            let msg = format!(
                "{INVALID_ARG}cannot make {}: {why}",
                expr_text(check, Some(*arg0))
            );
            error(check, span(check, *arg0), Code::InvalidMake, msg);
            return false;
        }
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
    let refuse = |check: &mut Checker<'_>, at: &Operand, why: String| {
        let msg = format!("invalid copy: {why}");
        error(check, span_of(check, at), Code::InvalidCopy, msg);
        false
    };
    let into = match slice_elem(check, x) {
        Ok(into) => into,
        Err(why) => return refuse(check, x, why),
    };
    // The bytes of a string can be copied into a `[]byte`.
    if bytes_from(check, x, y).is_none() {
        let from = match slice_elem(check, y) {
            Ok(from) => from,
            Err(_) if all_basic(check.store, y.typ, Info::STRING) => Basic::Byte.id(),
            Err(why) => return refuse(check, y, why),
        };
        if !identical(check.store, into, from) {
            let why = format!(
                "arguments {} and {} have different element types {} and {}",
                operand_text(check, x),
                operand_text(check, y),
                type_text(check, into),
                type_text(check, from)
            );
            return refuse(check, x, why);
        }
    }
    record_builtin(check, call.call.fun, Some(Basic::Int.id()), &[x.typ, y.typ]);
    x.mode = Mode::Value;
    x.typ = Basic::Int.id();
    true
}
