//! Index and slice expressions of a value whose type is a type
//! parameter: the parts of Go's `indexExpr` and `sliceExpr` that go
//! through the types of a type set.

use gotypes::{Basic, Info, Map, Type, TypeId};

use crate::ask::{identical, specific, under, unders};
use crate::checker::Checker;
use crate::code::Code;
use crate::index::element;
use crate::operand::{Mode, Operand, operand_text, type_text};
use crate::report::{error, span_of};

/// What an index of a value gives.
pub enum Elements {
    /// Nothing: the value cannot be indexed.
    None,
    /// The element of a map for a key.
    Keyed(Map),
    /// The element at a place: the length, -1 where it is not known,
    /// the mode and the type of the element.
    Placed(i64, Mode, TypeId),
}

/// What an index of `x` gives, whose type is a type parameter: each
/// type of the type set must have elements of one type, and they are
/// all maps with one type of keys or none is. The length is the
/// smallest of the arrays, unless the first type has none.
pub fn elements_of_each(check: &mut Checker<'_>, x: &Operand) -> Elements {
    let mut mode = Mode::Variable;
    let mut length = -1;
    let (mut first_key, mut first_elem) = (None, None);
    for &under in unders(check.store, x.typ).as_slice() {
        let node = under.map(|under| check.store.types.get(under));
        let (len, key, elem) = if let Some(Type::Map(map)) = node {
            (-1, Some(map.key), map.elem)
        } else if let Some((len, placed, elem)) = element(check, x, node) {
            if placed == Mode::Value {
                mode = Mode::Value;
            }
            (len, None, elem)
        } else {
            return Elements::None;
        };
        let Some(first_elem) = first_elem else {
            length = len;
            (first_key, first_elem) = (key, Some(elem));
            continue;
        };
        let same_keys = match (first_key, key) {
            (None, None) => true,
            (Some(first), Some(key)) => identical(check.store, first, key),
            _ => false,
        };
        if !same_keys || !identical(check.store, first_elem, elem) {
            return Elements::None;
        }
        if len >= 0 && len < length {
            length = len;
        }
    }
    match (first_key, first_elem) {
        (Some(key), Some(elem)) => Elements::Keyed(Map { key, elem }),
        (None, Some(elem)) => Elements::Placed(length, mode, elem),
        (_, None) => Elements::None,
    }
}

/// The type that `x` is sliced as, whose type is a type parameter:
/// what is under every type of the type set, where a string counts
/// as a slice of bytes, and one string makes it a string. None after
/// Go's error where the types share nothing, unless one of them was
/// a string.
pub fn sliced_as(check: &mut Checker<'_>, x: &Operand) -> Option<Type> {
    let terms = specific(check.store, x.typ).unwrap_or_default();
    if terms.is_empty() {
        let msg = format!(
            "cannot slice {}: no specific type in {}",
            operand_text(check, x),
            type_text(check, x.typ)
        );
        error(check, span_of(check, x), Code::NonSliceableOperand, msg);
        return None;
    }
    let mut has_string = false;
    let mut shared: Option<(TypeId, TypeId)> = None;
    for term in terms {
        let mut next = under(check.store, term.typ)?;
        let string = matches!(check.store.types.get(next), Type::Basic(basic) if basic.info().any(Info::STRING));
        if string {
            next = check.store.types.push(Type::Slice(Basic::Byte.id()));
            has_string = true;
        }
        let Some((first, so_far)) = shared else {
            shared = Some((term.typ, next));
            continue;
        };
        if !identical(check.store, so_far, next) {
            let msg = format!(
                "cannot slice {}: {} and {} have different underlying types",
                operand_text(check, x),
                type_text(check, first),
                type_text(check, term.typ)
            );
            error(check, span_of(check, x), Code::NonSliceableOperand, msg);
            // Go goes on with a string all the same, if it saw one.
            shared = None;
            break;
        }
    }
    if has_string {
        return Some(Type::Basic(Basic::String));
    }
    shared.map(|(_, under)| check.store.types.get(under))
}
