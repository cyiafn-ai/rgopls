//! Calls of built-in functions: Go's `builtin` of `builtins.go`, for
//! the functions of the universe.

use goconstant::{make_int64, make_unknown, string_len};
use gosyntax::ast::{CallExpr, ExprId, Pos};
use gotypes::{Basic, Builtin, ChanDir, Info, List, Object, Signature, Type, TypeId, VarKind};
use gotypes::{Name, default_type, is_type_param, is_valid};

use crate::appends::append;
use crate::arguments::expr_list;
use crate::ask::{identical, under, unders};
use crate::assign::assignment;
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::INVALID_OP;
use crate::ident::use_expr;
use crate::makes::{copy, make, new};
use crate::numbers::{complex, extreme, part};
use crate::operand::{Mode, Operand, expr_text, operand_text};
use crate::report::{at, error, span, span_of, within};
use crate::unsafes::{add, offsetof, size, slice, slice_data, string, string_data};
use crate::version::Since;

/// What every message about an argument that cannot be starts with.
pub const INVALID_ARG: &str = "invalid argument: ";

/// A call of the built-in function `id`, which is `e`, and its
/// arguments after they are checked: none for `make` and `new`,
/// which read their own.
pub struct Site<'c> {
    /// The call as written.
    pub call: CallExpr,
    /// The whole call.
    pub e: ExprId,
    /// The function.
    pub id: Builtin,
    /// The arguments as written.
    pub written: &'c [ExprId],
    /// The checked arguments.
    pub args: Vec<Operand>,
}

/// Checks the call `call`, which is `e`, of the built-in function
/// `id`: Go's `builtin`. The result is in `x` where it is true.
///
/// The argument of `len` and `cap` is a constant only if it calls
/// nothing and receives from no channel, so that is asked afresh for
/// it and the question of the expression around it is kept.
pub fn builtin(
    check: &mut Checker<'_>,
    x: &mut Operand,
    call: CallExpr,
    e: ExprId,
    id: Builtin,
) -> bool {
    let counts = matches!(id, Builtin::Len | Builtin::Cap);
    let outer = check.env.call_or_recv;
    if counts {
        check.env.call_or_recv = false;
    }
    let valid = checked(check, x, (call, e, id));
    if counts {
        check.env.call_or_recv = outer;
    }
    valid
}

/// [`builtin`] once the question of calls is set.
fn checked(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (call, e, id): (CallExpr, ExprId, Builtin),
) -> bool {
    let written = check.tree().list(call.args);
    if call.ellipsis.is_valid() && id != Builtin::Append {
        let msg = format!("{INVALID_OP}invalid use of ... with built-in {}", id.name());
        error(check, at(check, call.ellipsis), Code::InvalidDotDotDot, msg);
        for &arg in written {
            use_expr(check, arg, false);
        }
        return false;
    }
    let reads_own = matches!(id, Builtin::Make | Builtin::New | Builtin::Offsetof);
    let mut args = Vec::new();
    let found = if reads_own {
        written.len()
    } else {
        args = expr_list(check, written);
        if !args.iter().all(Operand::is_valid) {
            return false;
        }
        if let Some(first) = args.first() {
            *x = first.clone();
        }
        args.len()
    };
    let (least, more) = id.arity();
    let few = if found < least {
        "not enough"
    } else if !more && found > least {
        "too many"
    } else {
        let mut call = Site {
            call,
            e,
            id,
            written,
            args,
        };
        return by_name(check, x, &mut call);
    };
    let msg = format!(
        "{INVALID_OP}{few} arguments for {} (expected {least}, found {found})",
        expr_text(check, Some(e))
    );
    error(
        check,
        within(check, e, call.rparen),
        Code::WrongArgCount,
        msg,
    );
    false
}

/// The part of [`builtin`] that each function has for itself.
fn by_name(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    match call.id {
        Builtin::Len | Builtin::Cap => length(check, x, call),
        Builtin::Clear => clear(check, x, call),
        Builtin::Close => close(check, x, call),
        Builtin::Complex => complex(check, x, call),
        Builtin::Copy => copy(check, x, call),
        Builtin::Delete => delete(check, x, call),
        Builtin::Imag | Builtin::Real => part(check, x, call),
        Builtin::Make => make(check, x, call),
        Builtin::Max | Builtin::Min => extreme(check, x, call),
        Builtin::New => new(check, x, call),
        Builtin::Panic => {
            // A body with results that ends in this call ends.
            if check.env.results.is_some() {
                check.panics.insert((check.env.file, call.e));
            }
            let any = check.store.universe.empty_interface;
            assignment(check, x, Some(any), "argument to panic");
            no_value(check, x, call, &[any])
        }
        Builtin::Print | Builtin::Println => print(check, x, call),
        Builtin::Recover => {
            x.mode = Mode::Value;
            x.typ = check.store.universe.empty_interface;
            record_builtin(check, call.call.fun, Some(x.typ), &[]);
            true
        }
        Builtin::Append => append(check, x, call),
        Builtin::Add => add(check, x, call),
        Builtin::Alignof | Builtin::Sizeof => size(check, x, call),
        Builtin::Offsetof => offsetof(check, x, call),
        Builtin::Slice => slice(check, x, call),
        Builtin::SliceData => slice_data(check, x, call),
        Builtin::String => string(check, x, call),
        Builtin::StringData => string_data(check, x, call),
    }
}

/// Ends a call of a function without a result whose arguments have
/// the types `params`, unless `x` is invalid.
fn no_value(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>, params: &[TypeId]) -> bool {
    if !x.is_valid() {
        return false;
    }
    x.mode = Mode::NoValue;
    record_builtin(check, call.call.fun, None, params);
    true
}

/// The type under `typ`, read through a pointer to an array: Go's
/// `arrayPtrDeref` of the type under it.
pub fn under_of(check: &mut Checker<'_>, typ: TypeId) -> Option<Type> {
    let node = under_of_plain(check, typ)?;
    if let Type::Pointer(base) = node
        && let Some(array @ Type::Array(_)) = under_of_plain(check, base)
    {
        return Some(array);
    }
    Some(node)
}

/// `len(x)` and `cap(x)`.
fn length(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let is_len = call.id == Builtin::Len;
    let mut val = make_unknown();
    let mode = match under_of(check, x.typ) {
        Some(Type::Basic(basic)) if is_len && basic.info().any(Info::STRING) => {
            if x.is_const() {
                val = string_len(&x.val).map_or_else(
                    |_| make_unknown(),
                    |len| i64::try_from(len).map_or_else(|_| make_unknown(), make_int64),
                );
                Mode::Constant
            } else {
                Mode::Value
            }
        }
        Some(Type::Array(array)) if !check.env.call_or_recv => {
            let len = array.len.get();
            val = if len >= 0 {
                make_int64(len)
            } else {
                make_unknown()
            };
            Mode::Constant
        }
        Some(Type::Array(_) | Type::Slice(_) | Type::Chan(_)) => Mode::Value,
        Some(Type::Map(_)) if is_len => Mode::Value,
        Some(Type::Interface(_)) if counted_in_each(check, x.typ, is_len) => Mode::Value,
        Some(_) | None => {
            if under(check.store, x.typ).is_some_and(|under| is_valid(check.store, under)) {
                let code = if is_len {
                    Code::InvalidLen
                } else {
                    Code::InvalidCap
                };
                let msg = format!(
                    "{INVALID_ARG}{} for built-in {}",
                    operand_text(check, x),
                    call.id.name()
                );
                error(check, span_of(check, x), code, msg);
            }
            return false;
        }
    };
    if mode != Mode::Constant {
        record_builtin(check, call.call.fun, Some(Basic::Int.id()), &[x.typ]);
    }
    x.mode = mode;
    x.typ = Basic::Int.id();
    x.val = val;
    true
}

/// Whether `typ` is a type parameter and `len`, with `is_len`, or
/// `cap` counts a value of each type of its type set.
fn counted_in_each(check: &mut Checker<'_>, typ: TypeId, is_len: bool) -> bool {
    if !is_type_param(check.store, typ) {
        return false;
    }
    let unders = unders(check.store, typ);
    unders.as_slice().iter().all(|&under| {
        let node = under.and_then(|under| under_of(check, under));
        match node {
            Some(Type::Basic(basic)) => is_len && basic.info().any(Info::STRING),
            Some(Type::Array(_) | Type::Slice(_) | Type::Chan(_)) => true,
            Some(Type::Map(_)) => is_len,
            Some(_) | None => false,
        }
    })
}

/// `clear(x)`.
fn clear(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    check.verify_version(span(check, call.call.fun), Since::Go1_21, "clear");
    let unders = unders(check.store, x.typ);
    let clears = |&under: &Option<TypeId>| {
        let node = under.map(|under| check.store.types.get(under));
        matches!(node, Some(Type::Map(_) | Type::Slice(_)))
    };
    if !unders.as_slice().iter().all(clears) {
        let msg = format!(
            "{INVALID_ARG}cannot clear {}: argument must be (or constrained by) map or slice",
            operand_text(check, x)
        );
        error(check, span_of(check, x), Code::InvalidClear, msg);
        return false;
    }
    let typ = x.typ;
    no_value(check, x, call, &[typ])
}

/// `close(x)`.
fn close(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    for &under in unders(check.store, x.typ).as_slice() {
        let why = match under.map(|under| check.store.types.get(under)) {
            Some(Type::Chan(chan)) if chan.dir == ChanDir::RecvOnly => "receive-only channel",
            Some(Type::Chan(_)) => continue,
            Some(_) | None => "non-channel",
        };
        let msg = format!("{INVALID_OP}cannot close {why} {}", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidClose, msg);
        return false;
    }
    let typ = x.typ;
    no_value(check, x, call, &[typ])
}

/// The type under `typ`.
#[inline]
pub fn under_of_plain(check: &mut Checker<'_>, typ: TypeId) -> Option<Type> {
    under(check.store, typ).map(|under| check.store.types.get(under))
}

/// `delete(m, key)`. Each type of the type set of `m` is a map, all
/// with one type of keys.
fn delete(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let mut shared = None;
    for &under in unders(check.store, x.typ).as_slice() {
        let why = match (under.map(|under| check.store.types.get(under)), shared) {
            (Some(Type::Map(map)), Some(key)) if !identical(check.store, map.key, key) => {
                format!(
                    "maps of {} must have identical key types",
                    operand_text(check, x)
                )
            }
            (Some(Type::Map(map)), _) => {
                shared = Some(map.key);
                continue;
            }
            _ => format!("{} is not a map", operand_text(check, x)),
        };
        error(
            check,
            span_of(check, x),
            Code::InvalidDelete,
            format!("{INVALID_ARG}{why}"),
        );
        return false;
    }
    let typ = x.typ;
    let (Some(key), Some(given)) = (shared, call.args.get(1)) else {
        return false;
    };
    *x = given.clone();
    assignment(check, x, Some(key), "argument to delete");
    no_value(check, x, call, &[typ, key])
}

/// `print(..)` and `println(..)`.
fn print(check: &mut Checker<'_>, x: &mut Operand, call: &mut Site<'_>) -> bool {
    let context = format!("argument to built-in {}", call.id.name());
    let mut params = Vec::with_capacity(call.args.len());
    for a in &mut call.args {
        assignment(check, a, None, &context);
        if !a.is_valid() {
            return false;
        }
        params.push(a.typ);
    }
    no_value(check, x, call, &params)
}

/// Records the function type of the built-in function `fun` of a call
/// as Go's `makeSig` makes it: the result `result` and the default
/// types of `params`. The parentheses around `fun` get it too: Go's
/// `recordBuiltinType`.
pub fn record_builtin(
    check: &mut Checker<'_>,
    fun: ExprId,
    result: Option<TypeId>,
    params: &[TypeId],
) {
    record_made(
        check,
        fun,
        Made {
            result,
            params,
            variadic: false,
        },
    );
}

/// The function type of a call of a built-in function, as Go's
/// `makeSig` makes it.
#[derive(Clone, Copy)]
pub struct Made<'p> {
    /// The result, if there is one.
    pub result: Option<TypeId>,
    /// The parameters, whose default types are taken.
    pub params: &'p [TypeId],
    /// Whether the last parameter is `...T`.
    pub variadic: bool,
}

/// [`record_builtin`] for any function type `made`, also a variadic
/// one.
pub fn record_made(check: &mut Checker<'_>, fun: ExprId, made: Made<'_>) {
    let Made {
        result,
        params,
        variadic,
    } = made;
    let var = |check: &mut Checker<'_>, kind, typ| {
        let object = Object::var(kind, Pos::NONE, None, Name::EMPTY).of(Some(typ));
        check.store.objects.push(object)
    };
    let mut vars = Vec::with_capacity(params.len());
    for &param in params {
        let typ = default_type(check.store, param);
        vars.push(var(check, VarKind::Param, typ));
    }
    let params = check.store.types.tuple(&vars);
    let results = result.map(|result| var(check, VarKind::Result, result));
    let results = results.and_then(|result| check.store.types.tuple(&[result]));
    let signature = check.store.types.push_signature(Signature {
        recv: None,
        params,
        results,
        tparams: List::EMPTY,
        rparams: List::EMPTY,
        scope: None,
        variadic,
    });
    let mut f = fun;
    loop {
        if let Some(info) = check.found() {
            info.record(f, Mode::Builtin, signature, None);
        }
        let Built::Paren(paren) = kind(f) else {
            return;
        };
        f = check.tree().get(paren).x;
    }
}
