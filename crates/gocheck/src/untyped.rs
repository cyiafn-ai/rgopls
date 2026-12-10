//! Untyped operands and the types they take: Go's `updateExprType`,
//! `implicitTypeAndValue` and `convertUntyped`.

use goconstant::Value;
use gosyntax::ast::{ExprId, Pos, Tree};
use gotypes::{
    Basic, Info, Type, TypeId, TypeSet, all_basic, default_type, has_nil, is_basic, is_typed,
    is_valid, max_type, type_set, under,
};

use crate::binary::{is_comparison, is_shift};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::{invalid_conversion, representation};
use crate::deep::nested;
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, expr_text, type_text};
use crate::report::{error, span};

/// The operands of the untyped expression `x` that get its type with
/// it, and none for an expression that is never untyped. A `constant`
/// keeps its operands as they are, parentheses apart.
fn typed_along(tree: &Tree, x: ExprId, constant: bool) -> Option<[Option<ExprId>; 2]> {
    Some(match kind(x) {
        Built::Bad
        | Built::Star(_)
        | Built::Composite(_)
        | Built::KeyValue(_)
        | Built::Array(_)
        | Built::Map(_)
        | Built::Chan(_)
        | Built::Struct(_)
        | Built::Func(_)
        | Built::Interface(_)
        | Built::Ellipsis(_)
        | Built::Index(_)
        | Built::IndexList(_)
        | Built::Slice(_)
        | Built::TypeAssert(_)
        | Built::Other => return None,
        Built::Paren(paren) => [Some(tree.get(paren).x), None],
        Built::Unary(unary) if !constant => [Some(tree.get(unary).x), None],
        Built::Binary(binary) if !constant => {
            let binary = tree.get(binary);
            let first = (!is_comparison(binary.op)).then_some(binary.x);
            let second = first.filter(|_| !is_shift(binary.op)).map(|_| binary.y);
            [first, second]
        }
        Built::Call(_)
        | Built::Ident(_)
        | Built::BasicLit(_)
        | Built::Selector(_)
        | Built::Unary(_)
        | Built::Binary(_) => [None, None],
    })
}

/// Gives the untyped expression `x` the type `typ`, which is its
/// final one if it is typed or `last` says so: Go's
/// `updateExprType`.
///
/// The operands of an expression that is no constant get the type
/// too. A constant keeps its operands as they are, and its value
/// must fit the final type.
pub fn update_expr_type(check: &mut Checker<'_>, x: ExprId, typ: TypeId, last: bool) {
    let Some(old) = check.found().map(|info| info.slot(x)) else {
        return;
    };
    if !old.pending {
        return;
    }
    let Some(operands) = typed_along(check.tree(), x, old.mode == Mode::Constant) else {
        return;
    };
    for operand in operands.into_iter().flatten() {
        nested(check, |checker| {
            update_expr_type(checker, operand, typ, last);
        });
    }
    let untyped = (!last && !is_typed(check.store, typ)).then(|| under(check.store, typ));
    if let (Some(untyped), Some(info)) = (untyped.flatten(), check.found()) {
        info.amend(x, |slot| slot.typ = Some(untyped));
        return;
    }
    let value = check.found().and_then(|info| {
        let value = info.value_of(&old);
        info.forget(x);
        value
    });
    if old.lhs && !all_basic(check.store, typ, Info::INTEGER) {
        let msg = format!(
            "{INVALID_OP}shifted operand {} (type {}) must be integer",
            expr_text(check, Some(x)),
            type_text(check, typ)
        );
        error(check, span(check, x), Code::InvalidShiftOperand, msg);
        return;
    }
    if let (Some(val), Some(old_typ)) = (value, old.typ) {
        let mut c = Operand {
            mode: old.mode,
            expr: Some(x),
            typ: old_typ,
            val,
            id: None,
            ok_of: Pos::NONE,
        };
        convert_untyped(check, &mut c, typ);
        if !c.is_valid() {
            return;
        }
    }
    // Go asserts that a constant is recorded with a type of constants.
    // One without a value passes for a value of a defined type that
    // has the invalid type under it. A basic type is never the one:
    // the conversion before refuses what is no type of constants.
    if old.mode == Mode::Constant
        && !matches!(check.store.types.get(typ), Type::Basic(_))
        && is_valid(check.store, typ)
        && !all_basic(check.store, typ, Info::CONST_TYPE)
    {
        check.store.types.stick();
    }
    if let Some(info) = check.found() {
        info.put(x, typ, &old);
    }
}

/// The type that an untyped operand has where another is wanted, and
/// the value of a constant rounded to it.
type Implicit = (TypeId, Option<Value>);

/// The type and the value that the untyped operand `x` has where
/// the type `target` is wanted, or why it cannot have that type:
/// Go's `implicitTypeAndValue`. There is a value only for a
/// constant, the one rounded to the type.
pub fn implicit(check: &Checker<'_>, x: &Operand, target: TypeId) -> Result<Implicit, Code> {
    let store = &*check.store;
    if !x.is_valid() || is_typed(store, x.typ) || !is_valid(store, target) {
        return Ok((x.typ, None));
    }
    let no = Code::InvalidUntypedConversion;
    if !is_typed(store, target) {
        return max_type(store, x.typ, target)
            .map(|typ| (typ, None))
            .ok_or(no);
    }
    let nil = Ok((Basic::UntypedNil.id(), None));
    let Some(under) = under(store, target) else {
        return Err(no);
    };
    match store.types.get(under) {
        Type::Basic(basic) if x.is_const() => {
            let val = representation(check, x, basic)?;
            Ok((target, Some(val)))
        }
        Type::Basic(_) if x.is_nil() => {
            if has_nil(store, target) {
                nil
            } else {
                Err(no)
            }
        }
        Type::Basic(_) => {
            // A value that is no constant keeps its kind: a
            // boolean stays one, a number a number.
            let fits = [Info::BOOLEAN, Info::NUMERIC, Info::STRING]
                .iter()
                .any(|&info| is_basic(store, x.typ, info) && is_basic(store, target, info));
            if fits { Ok((target, None)) } else { Err(no) }
        }
        Type::Interface(_) if x.is_nil() => nil,
        Type::Interface(_) => {
            let empty = type_set(store, under).is_some_and(TypeSet::is_all);
            if empty {
                Ok((default_type(store, x.typ), None))
            } else {
                Err(no)
            }
        }
        Type::Pointer(_) | Type::Signature(_) | Type::Slice(_) | Type::Map(_) | Type::Chan(_)
            if x.is_nil() =>
        {
            nil
        }
        Type::Pointer(_)
        | Type::Signature(_)
        | Type::Slice(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Named(_)
        | Type::Alias(_) => Err(no),
    }
}

/// Gives the untyped operand `x` the type `target`, with Go's
/// error if it cannot have it: Go's `convertUntyped`.
pub fn convert_untyped(check: &mut Checker<'_>, x: &mut Operand, target: TypeId) {
    match implicit(check, x, target) {
        Err(code) => {
            let under = under(check.store, target).unwrap_or(target);
            invalid_conversion(check, code, x, under);
            x.invalidate();
        }
        Ok((typ, val)) => take(check, x, typ, val),
    }
}

/// Gives the operand `x` the type `typ` and the value `val` that
/// [`implicit`] found for it, and its expression with it.
pub fn take(check: &mut Checker<'_>, x: &mut Operand, typ: TypeId, val: Option<Value>) {
    if let Some(val) = val {
        x.val = val.clone();
        if let (Some(expr), Some(info)) = (x.expr, check.found()) {
            info.set_value(expr, val);
        }
    }
    if typ != x.typ {
        x.typ = typ;
        if let Some(expr) = x.expr {
            update_expr_type(check, expr, typ, false);
        }
    }
}
