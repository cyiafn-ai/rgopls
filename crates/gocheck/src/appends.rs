//! `append`: its case of Go's `builtin` and `sliceElem` of
//! `builtins.go`.

use gotypes::{Basic, Info, Type, TypeId};

use crate::arguments::{Callee, Params, arguments};
use crate::ask::{identical, unders};
use crate::assign::assignable_to;
use crate::builtins::{Made, Site, record_made};
use crate::checker::Checker;
use crate::code::Code;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span_of};

/// `append(s, x...)`. The result has the type of `s`.
pub fn append(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    let elem = match slice_elem(check, x) {
        Ok(elem) => elem,
        Err(why) => {
            let msg = format!("invalid append: {why}");
            error(check, span_of(check, x), Code::InvalidAppend, msg);
            return false;
        }
    };
    let typ = x.typ;
    // `append(bytes, y...)` takes the bytes of a string: every type
    // of the type set of `y` is a string or a `[]byte`, and one is a
    // string. A `[]byte` alone goes the usual way.
    let bytes = match &*call.args {
        [_, y] if call.call.ellipsis.is_valid() => {
            (bytes_from(check, x, y) == Some(true)).then_some(y.typ)
        }
        _ => None,
    };
    let params = if let Some(y) = bytes {
        vec![typ, y]
    } else {
        let slice = check.store.types.push(Type::Slice(elem));
        let callee = Callee {
            params: Params {
                types: vec![typ, slice],
                variadic: true,
            },
            sig: None,
            targs: Vec::new(),
            xlist: None,
            atargs: Vec::new(),
        };
        arguments(check, (call.call, call.e), &callee, &mut call.args);
        callee.params.types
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

/// The type of the elements of the slice `x`, or why `x` is none:
/// Go's `sliceElem`. Each type of a type set is a slice, all of one
/// type of elements.
pub fn slice_elem(check: &mut Checker<'_>, x: &Operand) -> Result<TypeId, String> {
    let mut shared = None;
    for &under in unders(check.store, x.typ).as_slice() {
        let Some(Type::Slice(elem)) = under.map(|under| check.store.types.get(under)) else {
            shared = None;
            break;
        };
        let first = *shared.get_or_insert(elem);
        if !identical(check.store, first, elem) {
            let [first, elem] = [first, elem].map(|typ| type_text(check, typ));
            let x = operand_text(check, x);
            return Err(format!(
                "mismatched slice element types {first} and {elem} in {x}"
            ));
        }
    }
    shared.ok_or_else(|| {
        let have = if x.is_nil() {
            "untyped nil".to_owned()
        } else {
            operand_text(check, x)
        };
        format!("argument must be a slice; have {have}")
    })
}

/// Whether `x` can be a `[]byte` and every type of the type set of
/// `y` is a `[]byte` or a string, which `append` and `copy` take the
/// bytes of, and then whether one of them is a string. None where it
/// is not so.
pub fn bytes_from(check: &mut Checker<'_>, x: &Operand, y: &Operand) -> Option<bool> {
    let bytes = check.store.types.push(Type::Slice(Basic::Byte.id()));
    assignable_to(check, x, bytes, false).ok()?;
    let mut has_string = false;
    for &under in unders(check.store, y.typ).as_slice() {
        match under.map(|under| check.store.types.get(under)) {
            Some(Type::Slice(elem)) if identical(check.store, elem, Basic::Byte.id()) => {}
            Some(Type::Basic(basic)) if basic.info().any(Info::STRING) => has_string = true,
            Some(_) | None => return None,
        }
    }
    Some(has_string)
}
