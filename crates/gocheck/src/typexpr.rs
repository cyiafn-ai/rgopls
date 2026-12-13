//! Types as written: Go's `typ`, `varType`, `typInternal` and
//! `arrayLength` of `typexpr.go`.

use goconstant::{Kind, int64_val, to_int};
use gosyntax::ast::{ArrayType, ChanDir as Written, ChanType, ExprId, Id, MapType};
use gosyntax::ast::{SelectorExpr, StarExpr};
use gotypes::{Array, Basic, Chan, ChanDir, Info, Len, Map, ObjId, ObjKind, Type, TypeId};
use gotypes::{is_generic, is_type_param, is_typed, is_valid};

use crate::ask::is_basic;
use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::representable_const;
use crate::deep::nested;
use crate::delayed::{Delayed, later};
use crate::expr::{INVALID_OP, expr};
use crate::ident::{ident, lookup, use_expr};
use crate::index::Indexed;
use crate::instances::instantiated;
use crate::interfaces::interface_type;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of, within};
use crate::resolve::ident_text;
use crate::selector::selector;
use crate::signature::func_type;
use crate::structs::struct_type;
use crate::version::Since;

/// The type that the expression `e` is: Go's `typ`.
pub fn type_expr(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let mut typ = Basic::Invalid.id();
    nested(check, |checker| typ = typ_internal(checker, e));
    declared(check, e, typ)
}

/// Records `typ` as the type that the expression `e` is, or the
/// invalid type with an error if it is a generic type, which needs
/// type arguments: the end of Go's `declaredType`.
///
/// The question whether it is generic is asked of every type that is
/// written, and an alias keeps from it what it stands for: one that
/// is asked while a type on its way is invalid for a moment, in the
/// report of a cycle, stays invalid.
#[inline]
fn declared(check: &mut Checker<'_>, e: ExprId, typ: TypeId) -> TypeId {
    if is_generic(check.store, typ) {
        return uninstantiated(check, e, typ);
    }
    recorded(check, e, typ)
}

/// Reports the generic type `typ`, written as `e` without type
/// arguments, and records the invalid type for it.
#[cold]
fn uninstantiated(check: &mut Checker<'_>, e: ExprId, typ: TypeId) -> TypeId {
    let msg = format!(
        "cannot use generic type {} without instantiation",
        type_text(check, typ)
    );
    error(check, span(check, e), Code::WrongTypeArgCount, msg);
    recorded(check, e, Basic::Invalid.id())
}

/// Records `typ` as the type that the expression `e` is.
#[inline]
pub fn recorded(check: &mut Checker<'_>, e: ExprId, typ: TypeId) -> TypeId {
    if let Some(info) = check.found() {
        info.record(e, Mode::TypeExpr, typ, None);
    }
    typ
}

/// The type that the expression `e` is, the right-hand side of the
/// declaration of the type name `def`: Go's `declaredType` with a
/// name.
///
/// Go hands the name down through parentheses to an interface type,
/// whose methods get the type of the name for their receiver if it
/// is a defined type (`interface_type`), and to nothing else. So only
/// those two are read here, and every other type goes the way of all
/// types without a name to carry.
#[inline]
pub fn defined_type(check: &mut Checker<'_>, e: ExprId, def: ObjId) -> TypeId {
    if matches!(kind(e), Built::Paren(_) | Built::Interface(_)) {
        named_type(check, e, def)
    } else {
        type_expr(check, e)
    }
}

/// [`defined_type`] for an expression in parentheses or an interface
/// type, and for what is inside the parentheses.
fn named_type(check: &mut Checker<'_>, e: ExprId, def: ObjId) -> TypeId {
    let typ = if let Built::Paren(paren) = kind(e) {
        let inner = check.tree().get(paren).x;
        let mut typ = Basic::Invalid.id();
        nested(check, |checker| typ = named_type(checker, inner, def));
        typ
    } else if let Built::Interface(written) = kind(e) {
        interface_type(check, written, Some(def))
    } else {
        return type_expr(check, e);
    };
    declared(check, e, typ)
}

/// The type of a variable that the expression `e` is: Go's
/// `varType`.
pub fn var_type(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let typ = type_expr(check, e);
    valid_var_type(check, e, typ);
    typ
}

/// Checks later that `typ`, written as `e`, can be the type of a
/// variable: Go's `validVarType`. A type parameter can be.
pub fn valid_var_type(check: &mut Checker<'_>, e: ExprId, typ: TypeId) {
    if is_type_param(check.store, typ) {
        return;
    }
    let file = check.env.file;
    later(check, Delayed::VarType { file, expr: e, typ });
}

/// The type that the selector `id`, the expression `e`, names in an
/// imported package, with Go's error for a value there: the selector
/// case of Go's `typInternal`. Any other selector is invalid.
fn selected_type(check: &mut Checker<'_>, id: Id<SelectorExpr>, e: ExprId) -> Option<TypeId> {
    let mut x = Operand::new();
    selector(check, &mut x, id, e, true);
    x.expr = Some(e);
    if x.mode == Mode::TypeExpr {
        return Some(x.typ);
    }
    if x.is_valid() {
        let msg = format!("{} is not a type", operand_text(check, &x));
        error(check, span_of(check, &x), Code::NotAType, msg);
    }
    None
}

/// The type that the expression `e` is, and the invalid type with an
/// error for what is none: Go's `typInternal`.
fn typ_internal(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    match kind(e) {
        Built::Bad => {}
        Built::Ident(id) => {
            let mut x = Operand::new();
            ident(check, &mut x, id, true);
            if x.mode == Mode::TypeExpr {
                return x.typ;
            }
        }
        Built::Selector(id) => {
            if let Some(typ) = selected_type(check, id, e) {
                return typ;
            }
        }
        Built::Paren(paren) => return type_expr(check, check.tree().get(paren).x),
        Built::Index(_) | Built::IndexList(_) => return instantiated_type(check, e),
        Built::Star(star) => {
            let star: StarExpr = check.tree().get(star);
            let base = var_type(check, star.x);
            if is_valid(check.store, base) {
                return check.store.types.push(Type::Pointer(base));
            }
        }
        Built::Array(array) => {
            let array: ArrayType = check.tree().get(array);
            if let Some(typ) = array_type(check, array) {
                return typ;
            }
        }
        Built::Map(map) => {
            let map: MapType = check.tree().get(map);
            let key = var_type(check, map.key);
            let elem = var_type(check, map.value);
            let file = check.env.file;
            let expr = map.key;
            later(check, Delayed::MapKey { file, expr, key });
            return check.store.types.push(Type::Map(Map { key, elem }));
        }
        Built::Chan(chan) => return chan_type(check, check.tree().get(chan)),
        Built::Struct(written) => {
            let written = check.tree().get(written);
            return struct_type(check, written);
        }
        Built::Func(func) => return func_type(check, func, e),
        Built::Interface(written) => return interface_type(check, written, None),
        Built::BasicLit(_)
        | Built::Unary(_)
        | Built::Binary(_)
        | Built::Call(_)
        | Built::Composite(_)
        | Built::FuncLit(_)
        | Built::Slice(_)
        | Built::TypeAssert(_) => not_a_type(check, e),
        // Dots are read where they are valid. The parser puts them
        // in a receiver too.
        Built::Ellipsis(_) => {
            let msg = "invalid use of ...".to_owned();
            error(check, span(check, e), Code::InvalidSyntaxTree, msg);
        }
        // The parser puts a key with a value only in a composite
        // literal.
        Built::KeyValue(_) => check.decline(Unchecked::Syntax),
    }
    Basic::Invalid.id()
}

/// Reports that the expression `e` is no type, and notes what it
/// refers to: the default case of Go's `typInternal`.
fn not_a_type(check: &mut Checker<'_>, e: ExprId) {
    let msg = format!("{} is not a type", expr_text(check, Some(e)));
    error(check, span(check, e), Code::NotAType, msg);
    use_expr(check, e, false);
}

/// Checks the type `e`, a generic type with type arguments: Go's
/// `instantiatedType` and `genericType`. Go makes no instance of a
/// type that is not generic, which is an error if the type is valid,
/// and none when a type argument is invalid. An alias of the invalid
/// type is the type itself, as in Go.
fn instantiated_type(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let Some(ix) = Indexed::of(check.tree(), e) else {
        return Basic::Invalid.id();
    };
    check.verify_version(
        within(check, e, ix.lbrack),
        Since::Go1_18,
        "type instantiation",
    );
    let (typ, cause) = generic_type(check, ix.x);
    if let Some(cause) = cause {
        let msg = format!("{INVALID_OP}{} ({cause})", expr_text(check, Some(e)));
        error(check, span(check, e), Code::NotAGenericType, msg);
    }
    // An alias of the invalid type stays what it is.
    if !is_valid(check.store, typ) {
        return typ;
    }
    let Some(targs) = type_list(check, ix) else {
        return Basic::Invalid.id();
    };
    instantiated(check, ix, typ, &targs)
}

/// The generic type that the expression `e` is, recorded for it, or
/// the invalid type with the cause if it is a valid type that is not
/// generic: Go's `genericType`.
pub fn generic_type(check: &mut Checker<'_>, e: ExprId) -> (TypeId, Option<String>) {
    let mut typ = Basic::Invalid.id();
    nested(check, |checker| typ = typ_internal(checker, e));
    let mut cause = None;
    if is_valid(check.store, typ) && !is_generic(check.store, typ) {
        cause = Some(format!("{} is not a generic type", type_text(check, typ)));
        typ = Basic::Invalid.id();
    }
    (recorded(check, e, typ), cause)
}

/// The type arguments that the indices of `ix` are, or none if one is
/// invalid: Go's `typeList`, which reads every one, also after one
/// that is invalid.
pub fn type_list(check: &mut Checker<'_>, ix: Indexed<'_>) -> Option<Vec<TypeId>> {
    let mut targs = Vec::with_capacity(1 + ix.rest.len());
    for arg in ix.indices() {
        targs.push(var_type(check, arg));
    }
    targs
        .iter()
        .all(|&targ| is_valid(check.store, targ))
        .then_some(targs)
}

/// The channel type that `chan` is.
fn chan_type(check: &mut Checker<'_>, chan: ChanType) -> TypeId {
    let dir = match chan.dir {
        Written::Both => ChanDir::SendRecv,
        Written::Send => ChanDir::SendOnly,
        Written::Recv => ChanDir::RecvOnly,
    };
    let elem = var_type(check, chan.value);
    check.store.types.push(Type::Chan(Chan { dir, elem }))
}

/// The slice or array type that `array` is, or none for an array
/// whose length is not one: the `ArrayType` case of Go's
/// `typInternal`.
fn array_type(check: &mut Checker<'_>, array: ArrayType) -> Option<TypeId> {
    let Some(len) = array.len else {
        let elem = var_type(check, array.elt);
        return Some(check.store.types.push(Type::Slice(elem)));
    };
    let len = if matches!(kind(len), Built::Ellipsis(_)) {
        let msg = "invalid use of [...] array (outside a composite literal)".to_owned();
        error(check, span(check, len), Code::BadDotDotDotSyntax, msg);
        None
    } else {
        array_length(check, len)
    };
    let elem = var_type(check, array.elt);
    let len = Len::new(len?);
    Some(check.store.types.push(Type::Array(Array { elem, len })))
}

/// The length of an array that the expression `e` is, or none with an
/// error for what is no length: Go's `arrayLength`.
///
/// A name that is no constant is refused before it is checked, so
/// that a type parameter list read as an array gets a clear message.
fn array_length(check: &mut Checker<'_>, e: ExprId) -> Option<i64> {
    let code = Code::InvalidArrayLen;
    if let Built::Ident(id) = kind(e) {
        let name = ident_text(check, id);
        let obj = lookup(check, name);
        let object = obj.and_then(|obj| check.store.objects.get(obj));
        let msg = match object.map(|object| object.kind) {
            None => format!("undefined array length {name} or missing type constraint"),
            Some(ObjKind::Const(_)) => String::new(),
            Some(_) => format!("invalid array length {name}"),
        };
        if !msg.is_empty() {
            error(check, span(check, id), code, msg);
            return None;
        }
    }
    let mut x = Operand::new();
    expr(check, &mut x, e);
    if x.mode != Mode::Constant {
        if x.is_valid() {
            let msg = format!("array length {} must be constant", operand_text(check, &x));
            error(check, span_of(check, &x), code, msg);
        }
        return None;
    }
    let integer = is_basic(check.store, x.typ, Info::INTEGER);
    if integer || !is_typed(check.store, x.typ) {
        let val = to_int(&x.val);
        if val.kind() == Kind::Int
            && representable_const(check, &val, Basic::Int).is_ok()
            && let Ok((len, true)) = int64_val(&val)
            && len >= 0
        {
            return Some(len);
        }
    }
    let text = operand_text(check, &x);
    let msg = if integer {
        format!("invalid array length {text}")
    } else {
        format!("array length {text} must be integer")
    };
    error(check, span_of(check, &x), code, msg);
    None
}
