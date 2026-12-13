//! The elements of a map literal: the map case of Go's
//! `compositeLit` of `literals.go`, and `keyVal` of `expr.go`.

use std::collections::HashMap;
use std::ptr::from_ref;
use std::sync::Arc;

use goconstant::{
    Kind, Val, Value, float64_val, imag, int64_val, real, to_float, to_int, uint64_val,
};
use gosyntax::ast::ExprId;
use gotypes::{Map, Store, TypeId};

use crate::ask::identical;
use crate::assign::assignment;
use crate::binary::is_plain_interface;
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::literals::element;
use crate::operand::Operand;
use crate::report::{error, span, span_of};

/// The context of the assignment of a key or an element.
const CONTEXT: &str = "map literal";

/// A constant key of a map literal as Go compares it with the other
/// keys: what Go's `keyVal` gives.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// The unknown value, which is equal to itself.
    Unknown,
    /// A boolean.
    Bool(bool),
    /// A string.
    Text(Arc<[u8]>),
    /// A whole number that a signed integer of 64 bits holds,
    /// whatever kind of number the constant is.
    Int(i64),
    /// A whole number that only an unsigned one holds.
    Uint(u64),
    /// The bits of the `float64` nearest to a number that is not
    /// whole.
    Float(u64),
    /// The bits of the two `float64` of a complex number.
    Complex(u64, u64),
    /// A whole number past 64 bits: where its value is kept. Go
    /// compares the pointers to two such numbers, so only a number
    /// that two keys share is twice there.
    Shared(usize),
}

/// The constant keys that a map literal has so far.
#[derive(Default)]
struct Keys {
    /// Each key with the types it was written with.
    visited: HashMap<Key, Vec<TypeId>>,
    /// The values of the keys that are [`Key::Shared`], so that the
    /// place of none is given to another value.
    kept: Vec<Value>,
}

/// Checks the elements `elts` of a literal of the map type `map`.
/// `x` is an operand to work with.
///
/// A constant key must not be there twice. If the keys are of an
/// interface type, two equal constants of two types are two keys.
pub fn map_lit(check: &mut Checker<'_>, x: &mut Operand, elts: &[ExprId], map: Map) {
    let by_type = is_plain_interface(check, map.key);
    let mut keys = Keys::default();
    for &elt in elts {
        let Built::KeyValue(pair) = kind(elt) else {
            let msg = "missing key in map literal".to_owned();
            error(check, span(check, elt), Code::MissingLitKey, msg);
            continue;
        };
        let pair = check.tree().get(pair);
        element(check, x, pair.key, map.key);
        assignment(check, x, Some(map.key), CONTEXT);
        if !x.is_valid() {
            continue;
        }
        if x.is_const() && is_duplicate(check.store, &mut keys, x, by_type) {
            let msg = format!("duplicate key {} in map literal", x.val);
            error(check, span_of(check, x), Code::DuplicateLitKey, msg);
            continue;
        }
        element(check, x, pair.value, map.elem);
        assignment(check, x, Some(map.elem), CONTEXT);
    }
}

/// Whether the constant key `x` is among `keys` already, and notes
/// it there. With `by_type` only a key of an identical type counts.
fn is_duplicate(store: &mut Store, keys: &mut Keys, x: &Operand, by_type: bool) -> bool {
    let Some(key) = key_val(&x.val) else {
        return false;
    };
    if matches!(key, Key::Shared(_)) {
        keys.kept.push(x.val.clone());
    }
    let visited = keys.visited.entry(key);
    if !by_type {
        let mut duplicate = true;
        visited.or_insert_with(|| {
            duplicate = false;
            Vec::new()
        });
        return duplicate;
    }
    let types = visited.or_default();
    let duplicate = types.iter().any(|&typ| identical(store, typ, x.typ));
    types.push(x.typ);
    duplicate
}

/// What Go compares of the constant `val` that is a key: Go's
/// `keyVal`. A complex number without an imaginary part counts as
/// its real part and a float that is whole as the integer, so that
/// `1`, `1.0` and `1 + 0i` are one key.
///
/// None for a whole number past 64 bits that is kept as a float: Go
/// makes a new integer of it each time and compares where that is,
/// so no two are equal.
fn key_val(val: &Value) -> Option<Key> {
    let number = match val.kind() {
        Kind::Unknown => return Some(Key::Unknown),
        Kind::Bool => return Some(Key::Bool(matches!(val.val(), Val::Bool(true)))),
        Kind::String => {
            let Val::String(text) = val.val() else {
                return None;
            };
            return Some(Key::Text(text));
        }
        Kind::Int | Kind::Float => val.clone(),
        Kind::Complex => {
            let float = to_float(val);
            if float.kind() != Kind::Float {
                let (re, im) = (real(val).ok()?, imag(val).ok()?);
                let bits = |part: &Value| float64_val(part).map_or(0, |(part, _)| part.to_bits());
                return Some(Key::Complex(bits(&re), bits(&im)));
            }
            float
        }
    };
    let whole = to_int(&number);
    if whole.kind() != Kind::Int {
        let (float, _) = float64_val(&number).ok()?;
        return Some(Key::Float(float.to_bits()));
    }
    if let Ok((small, true)) = int64_val(&whole) {
        Some(Key::Int(small))
    } else if let Ok((small, true)) = uint64_val(&whole) {
        Some(Key::Uint(small))
    } else {
        // Only a float is past 64 bits in a key: no integer type holds
        // such a number.
        match number.val() {
            Val::Rat(exact) => Some(Key::Shared(from_ref(exact).addr())),
            Val::None
            | Val::Bool(_)
            | Val::String(_)
            | Val::Int64(_)
            | Val::Int(_)
            | Val::Float(_) => None,
        }
    }
}
