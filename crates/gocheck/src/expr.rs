//! Checking an expression: Go's `rawExpr`, `exprInternal`, `expr` and
//! `exprOrType` of `expr.go`, and `basicLit` of `literals.go`.

use goconstant::{Kind, make_from_literal};
use gosyntax::ast::{BasicLit, ExprId, Id, StarExpr};
use gosyntax::token::Token;
use gotypes::{Basic, List, Type, is_generic, is_typed};
use gounicode::lossy;

use crate::ask::{identical, unders};
use crate::assert::type_assert;
use crate::binary::binary;
use crate::built::{Built, Unchecked, kind};
use crate::call::call_expr;
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::overflow;
use crate::cycles::is_complete;
use crate::deep::nested;
use crate::ident::ident;
use crate::index::{Indexed, index_expr, slice_expr};
use crate::literals::{composite_lit, func_lit};
use crate::operand::{Mode, Operand, expr_text, operand_text, source_text};
use crate::report::{error, span, span_of};
use crate::selector::selector;
use crate::typexpr::{type_expr, valid_var_type};
use crate::unary::unary;
use crate::version::Since;

/// What every message about an operation that cannot be starts with.
pub const INVALID_OP: &str = "invalid operation: ";

/// The longest number that Go reads as a constant, in bytes.
const LONGEST_NUMBER: usize = 10_000;

/// The tokens of the literals and the untyped type of each.
const LITERALS: [(Token, Basic); 5] = [
    (Token::Int, Basic::UntypedInt),
    (Token::Float, Basic::UntypedFloat),
    (Token::Imag, Basic::UntypedComplex),
    (Token::Char, Basic::UntypedRune),
    (Token::String, Basic::UntypedString),
];

/// What an expression is as a statement: Go's `exprKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprKind {
    /// A conversion, which is no statement.
    Conversion,
    /// An expression whose value must be used.
    Expression,
    /// A call or a receive, which may stand alone, or an expression
    /// whose error is reported already.
    Statement,
}

/// Checks the expression `e` and records what it is: Go's
/// `rawExpr`. The answer says whether it may stand as a statement.
/// Unless `generic` allows it, a generic type without type arguments
/// is an error.
#[inline]
pub fn raw_expr(check: &mut Checker<'_>, x: &mut Operand, e: ExprId, generic: bool) -> ExprKind {
    let mut what = ExprKind::Statement;
    nested(check, |checker| {
        what = expr_internal(checker, x, e);
        if !generic {
            non_generic(checker, x);
        }
        record(checker, x);
    });
    what
}

/// Reports the operand `x` if it is a generic type, which needs type
/// arguments, and makes it invalid: Go's `nonGeneric`. Asking what an
/// alias stands for keeps the answer, as in Go: one that is asked
/// while a type on its way is invalid for a moment, in the report of
/// a cycle, stays invalid.
#[inline]
pub fn non_generic(check: &mut Checker<'_>, x: &mut Operand) {
    if x.is_valid() && x.mode != Mode::NoValue && is_generic(check.store, x.typ) {
        not_instantiated(check, x);
    }
}

/// Reports the operand `x`, a generic type without type arguments,
/// and makes it invalid.
#[cold]
fn not_instantiated(check: &mut Checker<'_>, x: &mut Operand) {
    let msg = format!(
        "cannot use generic type {} without instantiation",
        expr_text(check, x.expr)
    );
    error(check, span_of(check, x), Code::WrongTypeArgCount, msg);
    x.invalidate();
    x.typ = Basic::Invalid.id();
}

/// Records the type and the value of the operand `x` for its
/// expression: the end of Go's `rawExpr` with its `record`. An
/// untyped operand is remembered instead, because an outer
/// expression may still give it a type.
fn record(check: &mut Checker<'_>, x: &Operand) {
    let (Some(e), true) = (x.expr, x.is_valid()) else {
        return;
    };
    let val = x.is_const().then(|| x.val.clone());
    // Go records no value as the empty tuple, which it writes `()`,
    // and keeps the type the operand had.
    let typ = if x.mode == Mode::NoValue {
        check.store.types.push(Type::Tuple(List::EMPTY))
    } else {
        x.typ
    };
    let typed = is_typed(check.store, typ);
    if let Some(info) = check.found() {
        if typed {
            info.record(e, x.mode, typ, val);
        } else {
            info.remember(e, x.mode, x.typ, val);
        }
    }
}

/// Checks the expression `e` by its kind: Go's `exprInternal`.
///
/// Go ends an expression whose error it has reported as a statement,
/// so that no one says it is not used, but a name, a selector and a
/// type are expressions whatever they are.
fn expr_internal(check: &mut Checker<'_>, x: &mut Operand, e: ExprId) -> ExprKind {
    x.invalidate();
    x.typ = Basic::Invalid.id();
    let mut what = None;
    match kind(e) {
        Built::Bad => {}
        Built::Ident(id) => {
            ident(check, x, id, false);
            what = Some(ExprKind::Expression);
        }
        Built::BasicLit(lit) => basic_lit(check, x, lit),
        Built::Paren(paren) => what = Some(raw_expr(check, x, check.tree().get(paren).x, false)),
        // A call gives the operand its expression itself.
        Built::Call(call) => return call_expr(check, x, check.tree().get(call), e),
        Built::Selector(id) => {
            selector(check, x, id, e, false);
            what = Some(ExprKind::Expression);
        }
        Built::Index(_) | Built::IndexList(_) => match Indexed::of(check.tree(), e) {
            Some(ix) => index_expr(check, x, ix),
            None => check.decline(Unchecked::Syntax),
        },
        Built::Slice(id) => slice_expr(check, x, check.tree().get(id), e),
        Built::TypeAssert(id) => type_assert(check, x, id, e),
        Built::Composite(id) => {
            let hint = check.hint.take();
            composite_lit(check, x, (id, e), hint);
        }
        Built::FuncLit(id) => func_lit(check, x, (id, e)),
        Built::Star(id) => star(check, x, check.tree().get(id)),
        Built::Unary(id) => {
            let unary_expr = check.tree().get(id);
            unary(check, x, unary_expr, e);
            if x.is_valid() && unary_expr.op == Token::Arrow {
                what = Some(ExprKind::Statement);
            }
        }
        Built::Binary(id) => binary(check, x, check.tree().get(id), e),
        Built::Array(_)
        | Built::Map(_)
        | Built::Chan(_)
        | Built::Struct(_)
        | Built::Func(_)
        | Built::Interface(_) => {
            x.mode = Mode::TypeExpr;
            x.typ = type_expr(check, e);
            what = Some(ExprKind::Expression);
        }
        // The parser gives a key with a value only as an element of a
        // composite literal, which reads it itself.
        Built::KeyValue(_) | Built::Ellipsis(_) => {
            check.decline(Unchecked::Syntax);
        }
    }
    x.expr = Some(e);
    x.stand_in = None;
    what.unwrap_or_else(|| {
        if x.is_valid() {
            ExprKind::Expression
        } else {
            ExprKind::Statement
        }
    })
}

/// Checks `*x`: a pointer type, or what a pointer points to.
fn star(check: &mut Checker<'_>, x: &mut Operand, star: StarExpr) {
    expr_or_type(check, x, star.x, false);
    if !x.is_valid() {
        return;
    }
    if x.mode == Mode::TypeExpr {
        valid_var_type(check, star.x, x.typ);
        x.typ = check.store.types.push(Type::Pointer(x.typ));
        return;
    }
    // Each type of a type set must be a pointer, all to one type.
    let mut shared = None;
    for &pointer in unders(check.store, x.typ).as_slice() {
        let pointer = pointer.map(|under| check.store.types.get(under));
        let (what, rest) = match (pointer, shared) {
            (Some(Type::Pointer(base)), Some(shared)) if !identical(check.store, base, shared) => {
                ("pointers of ", " must have identical base types")
            }
            (Some(Type::Pointer(base)), _) => {
                shared = Some(base);
                continue;
            }
            _ => ("cannot indirect ", ""),
        };
        let msg = format!("{INVALID_OP}{what}{}{rest}", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidIndirection, msg);
        x.invalidate();
        return;
    }
    match shared {
        Some(base) if is_complete(check, base) => {
            x.mode = Mode::Variable;
            x.typ = base;
        }
        Some(_) | None => x.invalidate(),
    }
}

/// What an expression may be besides a value, where it is read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// A value only.
    Value,
    /// A value or a type: the argument of `new`.
    ValueOrType,
    /// Anything that is not the missing result of a call.
    Any,
}

/// Checks the expression `e`, which must be a value: Go's `expr`.
pub fn expr(check: &mut Checker<'_>, x: &mut Operand, e: ExprId) {
    raw_expr(check, x, e, false);
    exclude(check, x, Wanted::Value);
    single_value(check, x);
}

/// Checks the expression `e`, which must be a value and may be
/// generic: Go's `genericExpr`. No value is generic yet, so only the
/// error for a generic type differs from [`expr`]: it is no
/// expression.
pub fn generic_expr(check: &mut Checker<'_>, x: &mut Operand, e: ExprId) {
    raw_expr(check, x, e, true);
    exclude(check, x, Wanted::Value);
    single_value(check, x);
}

/// Checks the expression `e`, which may be a type: Go's
/// `exprOrType`. With `generic` it may be a generic type.
pub fn expr_or_type(check: &mut Checker<'_>, x: &mut Operand, e: ExprId, generic: bool) {
    raw_expr(check, x, e, generic);
    exclude(check, x, Wanted::Any);
    single_value(check, x);
}

/// Reports the operand `x` if it is the several values of a call,
/// and makes it invalid: Go's `singleValue`.
fn single_value(check: &mut Checker<'_>, x: &mut Operand) {
    if x.mode == Mode::Value && matches!(check.store.types.get(x.typ), Type::Tuple(_)) {
        let msg = format!(
            "multiple-value {} in single-value context",
            operand_text(check, x)
        );
        error(check, span_of(check, x), Code::TooManyValues, msg);
        x.invalidate();
    }
}

/// Reports the operand `x` if it is what is not `wanted`, and makes
/// it invalid: Go's `exclude`.
pub fn exclude(check: &mut Checker<'_>, x: &mut Operand, wanted: Wanted) {
    let (code, what) = if x.mode == Mode::NoValue {
        let what = if wanted == Wanted::Value {
            "used as value"
        } else {
            "used as value or type"
        };
        (Code::TooManyValues, what)
    } else if x.mode == Mode::Builtin && wanted != Wanted::Any {
        (Code::UncalledBuiltin, "must be called")
    } else if x.mode == Mode::TypeExpr && wanted == Wanted::Value {
        (Code::NotAnExpr, "is not an expression")
    } else {
        return;
    };
    let msg = format!("{} {what}", operand_text(check, x));
    error(check, span_of(check, x), code, msg);
    x.invalidate();
}

/// Reports a number that is written in a way the Go version of
/// the file does not have: Go's `langCompat`.
fn lang_compat(check: &mut Checker<'_>, lit: Id<BasicLit>, kind: Token, text: &[u8]) {
    if text.len() <= 2 || check.env.lang.allows(Since::Go1_13) {
        return;
    }
    let what = if text.contains(&b'_') {
        "underscore in numeric literal"
    } else if text.first() != Some(&b'0') {
        return;
    } else {
        match text.get(1).map(u8::to_ascii_lowercase) {
            Some(b'b') => "binary literal",
            Some(b'o') => "0o/0O-style octal literal",
            Some(b'x') if kind != Token::Int => "hexadecimal floating-point literal",
            Some(_) | None => return,
        }
    };
    check.verify_version(span(check, lit), Since::Go1_13, what);
}

/// Checks a literal: Go's `basicLit`. The caller gives the operand
/// its expression, which nothing here reads.
fn basic_lit(check: &mut Checker<'_>, x: &mut Operand, lit: Id<BasicLit>) {
    let node: BasicLit = check.tree().get(lit);
    let text = node.value(check.src());
    if matches!(node.kind, Token::Int | Token::Float | Token::Imag) {
        lang_compat(check, lit, node.kind, &text);
        if text.len() > LONGEST_NUMBER {
            let start = lossy(text.get(..10).unwrap_or_default());
            let msg = format!(
                "excessively long constant: {start}... ({} chars)",
                text.len()
            );
            error(check, span(check, lit), Code::InvalidConstVal, msg);
            return;
        }
    }
    let val = make_from_literal(&text, node.kind).ok();
    let known = val.filter(|val| val.kind() != Kind::Unknown);
    let typ = LITERALS.iter().find(|(token, _)| *token == node.kind);
    let (Some(val), Some((_, typ))) = (known, typ) else {
        let msg = format!("malformed constant: {}", source_text(check, &text));
        error(check, span(check, lit), Code::InvalidConstVal, msg);
        return;
    };
    x.mode = Mode::Constant;
    x.typ = typ.id();
    x.val = val;
    overflow(check, x, node.pos);
}
