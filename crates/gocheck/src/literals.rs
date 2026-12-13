//! Composite literals: Go's `compositeLit` and `indexedElts` of
//! `literals.go`. The elements of a struct literal are in
//! `structlit.rs` and those of a map literal in `maplit.rs`.

use std::collections::HashSet;

use goconstant::int64_val;
use gosyntax::ast::{CompositeLit, ExprId, FuncLit, Id};
use gotypes::{Array, Basic, Len, Type, TypeId, is_valid};

use crate::ask::common_under;
use crate::assign::assignment;
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::is_complete;
use crate::delayed::{Delayed, later};
use crate::expr::generic_expr;
use crate::ident::use_expr;
use crate::index::{Index, index};
use crate::maplit::map_lit;
use crate::operand::{Mode, Operand, expr_text, type_text};
use crate::report::{error, span};
use crate::signature::signature;
use crate::structlit::struct_lit;
use crate::typexpr::{recorded, type_expr, var_type};

/// A composite literal and the expression that it is.
pub type Written = (Id<CompositeLit>, ExprId);

/// The types of a composite literal.
#[derive(Clone, Copy)]
pub struct Literal {
    /// The type of the literal.
    pub typ: TypeId,
    /// The type whose elements are written: what a pointer `typ`
    /// points to where the type of the literal is left out.
    pub base: TypeId,
    /// Whether the literal is an element of another and has its type
    /// from that.
    pub is_elem: bool,
}

/// Checks the composite literal `lit`: Go's `compositeLit`. `hint` is
/// the type of the elements of the literal around it, which the
/// literal has if it has none written. The operand comes in invalid,
/// and the caller gives it its expression.
pub fn composite_lit(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (lit, e): Written,
    hint: Option<TypeId>,
) {
    let written: CompositeLit = check.tree().get(lit);
    let literal = type_of_literal(check, (written, e), hint);
    // No literal is made of a type that is still being declared.
    if !is_complete(check, literal.base) {
        return;
    }
    let elts = check.tree().list(written.elts);
    let under = common_under(check.store, literal.base);
    match under.map(|under| check.store.types.get(under)) {
        Some(Type::Struct(fields)) => struct_lit(check, x, (written, e), (fields, literal.base)),
        Some(Type::Array(array)) => {
            let count = indexed_elts(check, elts, array.elem, array.len.get());
            if let (true, Some(under)) = (array.len.get() < 0, under) {
                close_array(check, under, (array.elem, count), written.ty);
            }
        }
        Some(Type::Slice(elem)) => {
            indexed_elts(check, elts, elem, -1);
        }
        Some(Type::Map(map)) => map_lit(check, x, elts, map),
        Some(
            Type::Basic(_)
            | Type::Pointer(_)
            | Type::Tuple(_)
            | Type::Signature(_)
            | Type::Union(_)
            | Type::Interface(_)
            | Type::Chan(_)
            | Type::Named(_)
            | Type::TypeParam(_)
            | Type::Alias(_),
        )
        | None => {
            if !no_literal(check, x, (elts, e), literal, under) {
                return;
            }
        }
    }
    x.mode = Mode::Value;
    x.typ = literal.typ;
}

/// The types of the literal `written`, which is `e`: its own if it
/// has one written, or else `hint`. Without either it has the invalid
/// type after Go's error, so that its elements are still read.
fn type_of_literal(
    check: &mut Checker<'_>,
    (written, e): (CompositeLit, ExprId),
    hint: Option<TypeId>,
) -> Literal {
    let (typ, base, is_elem) = if let Some(ty) = written.ty {
        let typ = open_array(check, ty).unwrap_or_else(|| type_expr(check, ty));
        (typ, typ, false)
    } else if let Some(hint) = hint {
        // A pointer type that is left out stands for `&T{}`.
        let pointer = common_under(check.store, hint).map(|under| check.store.types.get(under));
        let base = if let Some(Type::Pointer(base)) = pointer {
            base
        } else {
            hint
        };
        (hint, base, true)
    } else {
        let msg = "missing type in composite literal".to_owned();
        error(check, span(check, e), Code::UntypedLit, msg);
        (Basic::Invalid.id(), Basic::Invalid.id(), false)
    };
    Literal { typ, base, is_elem }
}

/// The array type that `ty` is if it is written `[...]T`, with a
/// length that is not known yet. Only the type of a composite literal
/// may be written so, and its elements say how long it is. The
/// parser gives the `...` of a length no type.
fn open_array(check: &mut Checker<'_>, ty: ExprId) -> Option<TypeId> {
    let Built::Array(array) = kind(ty) else {
        return None;
    };
    let array = check.tree().get(array);
    let Some(Built::Ellipsis(_)) = array.len.map(kind) else {
        return None;
    };
    let elem = var_type(check, array.elt);
    let len = Len::new(-1);
    Some(check.store.types.push(Type::Array(Array { elem, len })))
}

/// Gives the array type `array` of the elements `elem`, which was
/// written `[...]T` as `ty`, the length `count` that its literal
/// has, and records the type for `ty`, which nothing has read as a
/// type.
fn close_array(
    check: &mut Checker<'_>,
    array: TypeId,
    (elem, count): (TypeId, i64),
    ty: Option<ExprId>,
) {
    let len = Len::new(count);
    let types = &mut check.store.types;
    types.set(array, Type::Array(Array { elem, len }));
    if let (Some(ty), Some(info)) = (ty, check.found()) {
        info.record(ty, Mode::TypeExpr, array, None);
    }
}

/// Reads the elements `elts` of the literal `e` of a type that has
/// no literals, and reports the type unless it is invalid, which was
/// reported before. It is false after the report: the operand `x`
/// then stays invalid.
///
/// A key is not read, because nobody knows whether it would be the
/// name of a field.
fn no_literal(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (elts, e): (&[ExprId], ExprId),
    literal: Literal,
    under: Option<TypeId>,
) -> bool {
    for &elt in elts {
        let value = if let Built::KeyValue(pair) = kind(elt) {
            check.tree().get(pair).value
        } else {
            elt
        };
        use_expr(check, value, false);
    }
    if under.is_some_and(|under| !is_valid(check.store, under)) {
        return true;
    }
    let element = if literal.is_elem { " element" } else { "" };
    // The types of a type set share no underlying type.
    let cause = if under.is_none() {
        " (no common underlying type)"
    } else {
        ""
    };
    let typ = type_text(check, literal.typ);
    let msg = format!("invalid composite literal{element} type {typ}{cause}");
    error(check, span(check, e), Code::InvalidLit, msg);
    x.invalidate();
    false
}

/// Checks the expression `e`, an element or a key of a composite
/// literal whose elements or keys have the type `hint`: Go's
/// `genericExpr` with a hint. A composite literal without a type of
/// its own has that one.
///
/// Go hands the hint down with every expression. Here it waits in
/// the checker for the literal, which is read next and takes it, so
/// that no other expression carries it.
pub fn element(check: &mut Checker<'_>, x: &mut Operand, e: ExprId, hint: TypeId) {
    if let Built::Composite(_) = kind(e) {
        check.hint = Some(hint);
    }
    generic_expr(check, x, e);
}

/// The indices of an array or slice literal that have an element:
/// every one below `dense`, and those of `sparse`.
#[derive(Default)]
struct Indices {
    /// How many indices from 0 on have an element.
    dense: i64,
    /// The other indices that have one.
    sparse: HashSet<i64>,
}

impl Indices {
    /// Notes that the index `at` has an element. It is false if it
    /// had one.
    fn insert(&mut self, at: i64) -> bool {
        if (0..self.dense).contains(&at) {
            false
        } else if at == self.dense && !self.sparse.contains(&at) {
            self.dense += 1;
            true
        } else {
            self.sparse.insert(at)
        }
    }
}

/// Checks the elements `elts` of an array or slice literal whose
/// elements have the type `elem`, and their indices against the
/// length `length` if that is not negative: Go's `indexedElts`. The
/// answer is how long the literal is: one more than its highest
/// index.
///
/// Go counts the indices in 64 bits and goes on behind the highest
/// number at the lowest, which the count here does too.
fn indexed_elts(check: &mut Checker<'_>, elts: &[ExprId], elem: TypeId, length: i64) -> i64 {
    let mut visited = Indices::default();
    let (mut at, mut max) = (0_i64, 0_i64);
    for &elt in elts {
        let (value, valid) = if let Built::KeyValue(pair) = kind(elt) {
            let pair = check.tree().get(pair);
            let found = index(check, pair.key, length);
            if let Index::Constant(_, found) = found {
                at = found;
            } else if let Index::Variable(_) = found {
                let key = expr_text(check, Some(pair.key));
                let msg = format!("index {key} must be integer constant");
                error(check, span(check, elt), Code::InvalidLitIndex, msg);
            }
            (pair.value, matches!(found, Index::Constant(..)))
        } else if length >= 0 && at >= length {
            let msg = format!("index {at} is out of bounds (>= {length})");
            error(check, span(check, elt), Code::OversizeArrayLit, msg);
            (elt, false)
        } else {
            (elt, true)
        };
        if valid && !visited.insert(at) {
            let msg = format!("duplicate index {at} in array or slice literal");
            error(check, span(check, elt), Code::DuplicateLitKey, msg);
        }
        at = at.wrapping_add(1);
        max = max.max(at);
        let mut x = Operand::new();
        element(check, &mut x, value, elem);
        assignment(check, &mut x, Some(elem), "array or slice literal");
    }
    max
}

/// Checks the function literal `lit`, which is `e`: Go's `funcLit`.
/// Its scope reaches over the whole literal. The body is checked
/// later, before the scope around it changes, as part of the
/// declaration that the literal is in.
pub fn func_lit(check: &mut Checker<'_>, x: &mut Operand, (lit, e): (Id<FuncLit>, ExprId)) {
    let tree = check.tree();
    let written: FuncLit = tree.get(lit);
    let place = |pos| check.files.lift(check.env.file, pos);
    let extent = [place(tree.pos(e)), place(tree.end(e))];
    let read = signature(check, written.ty, extent, None, None);
    let sig = check.store.types.push_signature(read);
    recorded(check, written.ty.into(), sig);
    x.mode = Mode::Value;
    x.typ = sig;
    if check.conf.ignore_func_bodies {
        return;
    }
    let iota = check
        .env
        .iota
        .as_ref()
        .and_then(|iota| int64_val(iota).ok())
        .map(|(iota, _)| iota);
    let action = Delayed::FuncBody {
        file: check.env.file,
        body: written.body,
        sig,
        decl: check.env.decl,
        iota,
    };
    later(check, action);
}
