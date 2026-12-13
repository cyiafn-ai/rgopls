//! Index and slice expressions and the indices in them: Go's
//! `indexExpr`, `sliceExpr`, `singleIndex`, `index` and
//! `isValidIndex` of `index.go`. An index is also the key of an
//! element of an array or slice literal.

use goconstant::{int64_val, sign, string_len};
use gosyntax::ast::{ExprId, Pos, SliceExpr, Tree};
use gotypes::{Basic, Info, Map, Type, TypeId, is_type_param, is_typed, is_valid};

use crate::ask::{all_basic, under};
use crate::assign::{ask_target, assignment};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::constant::representable_const;
use crate::cycles::is_complete;
use crate::expr::{INVALID_OP, expr, expr_or_type, generic_expr, is_generic_function};
use crate::ident::use_expr;
use crate::indexset::{Elements, elements_of_each, sliced_as};
use crate::operand::{Mode, Operand, operand_text};
use crate::report::{error, span, span_of};
use crate::typexpr::var_type;
use crate::untyped::convert_untyped;

/// What every message about an argument that cannot be starts with.
const INVALID_ARG: &str = "invalid argument: ";

/// What an index is, with its type where it is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Index {
    /// No index, after an error.
    Invalid,
    /// An integer that is known only when the program runs.
    Variable(TypeId),
    /// A constant that is not negative.
    Constant(TypeId, i64),
}

impl Index {
    /// The type of the index, and the invalid type after an error:
    /// the type that Go's `index` returns.
    pub const fn typ(self) -> TypeId {
        match self {
            Self::Invalid => Basic::Invalid.id(),
            Self::Variable(typ) | Self::Constant(typ, _) => typ,
        }
    }
}

/// An index expression `x[i]`, or `x[i, j, ..]` with several: Go's
/// `indexedExpr`.
#[derive(Clone, Copy)]
pub struct Indexed<'t> {
    /// The whole expression.
    pub e: ExprId,
    /// What is indexed.
    pub x: ExprId,
    /// Where the `[` is.
    pub lbrack: Pos,
    /// The first index.
    pub first: ExprId,
    /// The indices after the first.
    pub rest: &'t [ExprId],
}

impl<'t> Indexed<'t> {
    /// The parts of `e` if it is an index expression. The parser
    /// gives at least two indices to a list.
    pub fn of(tree: &'t Tree, e: ExprId) -> Option<Self> {
        let built = kind(e);
        let (x, lbrack, first, rest) = if let Built::Index(id) = built {
            let node = tree.get(id);
            (node.x, node.lbrack, node.index, &[][..])
        } else if let Built::IndexList(id) = built {
            let node = tree.get(id);
            let (first, rest) = tree.list(node.indices).split_first()?;
            (node.x, node.lbrack, *first, rest)
        } else {
            return None;
        };
        Some(Self {
            e,
            x,
            lbrack,
            first,
            rest,
        })
    }

    /// The indices, in order.
    pub fn indices(self) -> impl Iterator<Item = ExprId> + 't {
        std::iter::once(self.first).chain(self.rest.iter().copied())
    }

    /// Notes what each index refers to.
    fn use_all(self, check: &mut Checker<'_>) {
        for e in self.indices() {
            use_expr(check, e, false);
        }
    }

    /// The one index that is read, after an error for the second if
    /// there are more: Go's `singleIndex`.
    fn single(self, check: &mut Checker<'_>) -> ExprId {
        if let Some(&second) = self.rest.first() {
            let msg = format!("{INVALID_OP}more than one index");
            error(check, span(check, second), Code::InvalidIndex, msg);
        }
        self.first
    }
}

/// Checks the index expression `ix`: Go's `indexExpr`. The answer
/// says whether `x` is a generic function that the indices give type
/// arguments to, which the caller instantiates.
pub fn index_expr(check: &mut Checker<'_>, x: &mut Operand, ix: Indexed<'_>) -> bool {
    expr_or_type(check, x, ix.x, true);
    if x.mode == Mode::Invalid {
        ix.use_all(check);
        return false;
    }
    if x.mode == Mode::TypeExpr {
        // Go reads the whole expression again as a type, and it is
        // one if that type is valid: an instance.
        x.invalidate();
        x.typ = var_type(check, ix.e);
        if is_valid(check.store, x.typ) {
            x.mode = Mode::TypeExpr;
        }
        return false;
    }
    if x.mode == Mode::Value {
        // Go asks first whether the value is a generic function to
        // instantiate, which reads the type under it.
        ask_target(check, x.typ);
        if is_generic_function(check.store, x.typ) {
            return true;
        }
    }
    indexed(check, x, ix);
    false
}

/// [`index_expr`] once `x` is a value that is no generic function.
fn indexed(check: &mut Checker<'_>, x: &mut Operand, ix: Indexed<'_>) {
    if !is_complete(check, x.typ) {
        x.invalidate();
        return;
    }
    let found = under(check.store, x.typ).map(|under| check.store.types.get(under));
    let inner = match found {
        Some(Type::Pointer(base)) => Some(base),
        Some(Type::Map(map)) => Some(map.elem),
        _ => None,
    };
    if inner.is_some_and(|inner| !is_complete(check, inner)) {
        x.invalidate();
        return;
    }
    let elements = match found {
        Some(Type::Map(map)) => Elements::Keyed(map),
        Some(Type::Interface(_)) if is_type_param(check.store, x.typ) => elements_of_each(check, x),
        _ => element(check, x, found).map_or(Elements::None, |(length, mode, elem)| {
            Elements::Placed(length, mode, elem)
        }),
    };
    let (length, mode, elem) = match elements {
        Elements::Placed(length, mode, elem) => (length, mode, elem),
        Elements::Keyed(map) => return map_index(check, x, map, ix),
        Elements::None => return cannot_index(check, x, ix),
    };
    x.mode = mode;
    x.typ = elem;
    let index_at = ix.single(check);
    index(check, index_at, length);
}

/// Checks the map index `ix` of `x`, a value of the map type `map`:
/// the map case of Go's `indexExpr`.
fn map_index(check: &mut Checker<'_>, x: &mut Operand, map: Map, ix: Indexed<'_>) {
    let index = ix.single(check);
    let mut key = Operand::new();
    generic_expr(check, &mut key, index);
    assignment(check, &mut key, Some(map.key), "map index");
    // The type of the element is known, whatever the key.
    x.mode = Mode::MapIndex;
    x.typ = map.elem;
}

/// The length, -1 where it is not known, the mode and the type of an element
/// of `x`, whose type has the type `found` under it, or none if `x`
/// has no elements to index.
pub fn element(
    check: &mut Checker<'_>,
    x: &Operand,
    found: Option<Type>,
) -> Option<(i64, Mode, TypeId)> {
    Some(match found {
        Some(Type::Basic(basic)) if basic.info().any(Info::STRING) => {
            // An indexed string is a byte that is no constant, also
            // where the string and the index are constants.
            let length = if x.is_const() { const_len(x) } else { -1 };
            (length, Mode::Value, Basic::Byte.id())
        }
        Some(Type::Array(array)) => {
            let mode = if x.mode == Mode::Variable {
                Mode::Variable
            } else {
                Mode::Value
            };
            (array.len.get(), mode, array.elem)
        }
        Some(Type::Pointer(base)) => {
            let found = under(check.store, base).map(|under| check.store.types.get(under));
            let Some(Type::Array(array)) = found else {
                return None;
            };
            (array.len.get(), Mode::Variable, array.elem)
        }
        Some(Type::Slice(elem)) => (-1, Mode::Variable, elem),
        _ => return None,
    })
}

/// Reports that `x` has no elements to index, and notes what the
/// indices of `ix` refer to.
fn cannot_index(check: &mut Checker<'_>, x: &mut Operand, ix: Indexed<'_>) {
    let msg = format!("cannot index {}", operand_text(check, x));
    error(check, span_of(check, x), Code::NonIndexableOperand, msg);
    ix.use_all(check);
    x.invalidate();
}

/// Checks the slice expression `slice`, which is `e`: Go's
/// `sliceExpr`.
///
/// The parser gives a slice with two colons both of its last
/// indices, a bad expression where one is missing, so Go's error
/// for a missing one is not built.
pub fn slice_expr(check: &mut Checker<'_>, x: &mut Operand, slice: SliceExpr, e: ExprId) {
    let indices = [slice.low, slice.high, slice.max];
    expr(check, x, slice.x);
    if !x.is_valid() {
        for index_at in indices.into_iter().flatten() {
            use_expr(check, index_at, false);
        }
        return;
    }
    let found = under(check.store, x.typ).map(|under| check.store.types.get(under));
    if let Some(Type::Pointer(base)) = found
        && !is_complete(check, base)
    {
        x.invalidate();
        return;
    }
    let found = if is_type_param(check.store, x.typ) {
        sliced_as(check, x)
    } else {
        found
    };
    let Some(length) = found.and_then(|found| sliced(check, x, found, (slice, e))) else {
        x.invalidate();
        return;
    };
    x.mode = Mode::Value;
    // What can be sliced is known for strings, arrays and pointers to
    // arrays, and it is their length.
    let max = if length >= 0 { length + 1 } else { -1 };
    let at = std::array::from_fn(|place| match indices.get(place).copied().flatten() {
        Some(index_at) => match index(check, index_at, max) {
            Index::Constant(_, at) => at,
            Index::Invalid | Index::Variable(_) => -1,
        },
        None if place == 0 => 0,
        None => length,
    });
    swapped(check, indices, at);
}

/// The type of what slicing `x` gives, set on `x`, and the length of
/// `x` where it is known, or none with Go's error where `x` cannot be
/// sliced. `found` is the type under the type of `x`.
fn sliced(
    check: &mut Checker<'_>,
    x: &mut Operand,
    found: Type,
    (slice, e): (SliceExpr, ExprId),
) -> Option<i64> {
    let mut length = -1;
    match found {
        Type::Basic(basic) if basic.info().any(Info::STRING) => {
            if slice.slice3 {
                let at = slice
                    .max
                    .map_or_else(|| span(check, e), |max| span(check, max));
                let msg = format!("{INVALID_OP}3-index slice of string");
                error(check, at, Code::InvalidSliceExpr, msg);
                return None;
            }
            if x.is_const() {
                length = const_len(x);
            }
            // A slice of an untyped string is a string that is no
            // constant.
            if !is_typed(check.store, x.typ) {
                x.typ = Basic::String.id();
            }
        }
        Type::Array(array) => {
            length = array.len.get();
            if x.mode != Mode::Variable {
                let msg = format!(
                    "cannot slice unaddressable value {}",
                    operand_text(check, x)
                );
                error(check, span_of(check, x), Code::NonSliceableOperand, msg);
                return None;
            }
            x.typ = slice_of(check, array.elem);
        }
        Type::Pointer(base)
            if let Some(Type::Array(array)) =
                under(check.store, base).map(|under| check.store.types.get(under)) =>
        {
            length = array.len.get();
            x.typ = slice_of(check, array.elem);
        }
        Type::Slice(_) => {}
        Type::Basic(_)
        | Type::Pointer(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Tuple(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Signature(_)
        | Type::Interface(_)
        | Type::Named(_)
        | Type::Alias(_) => {
            let msg = format!("cannot slice {}", operand_text(check, x));
            error(check, span_of(check, x), Code::NonSliceableOperand, msg);
            return None;
        }
    }
    Some(length)
}

/// The length of the constant string `x` in bytes.
fn const_len(x: &Operand) -> i64 {
    let len = string_len(&x.val)
        .ok()
        .and_then(|len| i64::try_from(len).ok());
    len.unwrap_or(-1)
}

/// The slice type of elements of the type `elem`.
fn slice_of(check: &mut Checker<'_>, elem: TypeId) -> TypeId {
    check.store.types.push(Type::Slice(elem))
}

/// Reports the first constant index of a slice that is below one
/// before it. `at` has the value of each index, and -1 where it is
/// not known.
fn swapped(check: &mut Checker<'_>, indices: [Option<ExprId>; 3], at: [i64; 3]) {
    for (place, &low) in at.iter().enumerate().take(2) {
        for (later, &high) in at.iter().enumerate().skip(place + 1) {
            // A known value comes from an index that is written.
            if let (true, Some(Some(written))) = (high >= 0 && high < low, indices.get(later)) {
                let msg = format!("invalid slice indices: {high} < {low}");
                error(check, span(check, *written), Code::SwappedSliceIndices, msg);
                return;
            }
        }
    }
}

/// Checks the index `e`, which must be below `max` if that is not
/// negative: Go's `index`.
pub fn index(check: &mut Checker<'_>, e: ExprId, max: i64) -> Index {
    let mut x = Operand::new();
    expr(check, &mut x, e);
    if !is_valid_index(check, &mut x, INDEX) {
        return Index::Invalid;
    }
    if !x.is_const() {
        return Index::Variable(x.typ);
    }
    // A constant index that passed is an integer of 64 bits, or
    // unknown.
    let Ok((at, true)) = int64_val(&x.val) else {
        return Index::Invalid;
    };
    if max >= 0 && at >= max {
        let msg = format!("{INVALID_ARG}index {at} out of bounds [0:{max}]");
        error(check, span_of(check, &x), Code::InvalidIndex, msg);
        return Index::Invalid;
    }
    Index::Constant(x.typ, at)
}

/// What an operand that counts or places is called, the code of its
/// errors, and whether it may be below zero: what Go's `isValidIndex`
/// is told.
#[derive(Clone, Copy)]
pub struct IndexRule {
    /// The code of the errors.
    pub code: Code,
    /// What the errors call the operand.
    pub what: &'static str,
    /// Whether a constant below zero passes.
    pub negative: bool,
}

/// The rule for an index.
const INDEX: IndexRule = IndexRule {
    code: Code::InvalidIndex,
    what: "index",
    negative: false,
};

/// Whether the operand `x` can be an index under `rule`, with Go's
/// error if not: Go's `isValidIndex`. An untyped constant becomes an
/// `int`. The unknown value passes.
pub fn is_valid_index(check: &mut Checker<'_>, x: &mut Operand, rule: IndexRule) -> bool {
    if !x.is_valid() {
        return false;
    }
    convert_untyped(check, x, Basic::Int.id());
    if !x.is_valid() {
        return false;
    }
    let why = if !all_basic(check.store, x.typ, Info::INTEGER) {
        "must be integer"
    } else if !x.is_const() {
        return true;
    } else if !rule.negative && sign(&x.val).is_ok_and(|sign| sign < 0) {
        "must not be negative"
    } else if representable_const(check, &x.val, Basic::Int).is_ok() {
        return true;
    } else {
        "overflows int"
    };
    let what = rule.what;
    let msg = format!("{INVALID_ARG}{what} {} {why}", operand_text(check, x));
    error(check, span_of(check, x), rule.code, msg);
    false
}
