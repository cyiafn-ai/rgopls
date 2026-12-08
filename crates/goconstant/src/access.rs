//! What a value holds, as the types of a machine: Go's `BoolVal`,
//! `StringVal`, `Int64Val` and the rest of its accessors.

use std::sync::Arc;

use gobig::{Accuracy, Float, Int, Rat};

use crate::misuse::Misuse;
use crate::text::Text;
use crate::value::{ROUNDING, Repr, Value, make_int};

/// The boolean that `x` is, and `false` for the unknown value: Go's
/// `BoolVal`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is neither.
pub const fn bool_val(x: &Value) -> Result<bool, Misuse> {
    match truth(x) {
        Ok(Some(truth)) => Ok(truth),
        Ok(None) => Ok(false),
        Err(misuse) => Err(misuse),
    }
}

/// The boolean that `x` is, and none for the unknown value.
pub const fn truth(x: &Value) -> Result<Option<bool>, Misuse> {
    match x.0 {
        Repr::Bool(truth) => Ok(Some(truth)),
        Repr::Unknown => Ok(None),
        Repr::String(_)
        | Repr::Int64(_)
        | Repr::Int(_)
        | Repr::Rat(_)
        | Repr::Float(_)
        | Repr::Complex(_) => Err(Misuse::Undefined),
    }
}

/// The bytes of the string that `x` is, and none for the unknown value:
/// Go's `StringVal`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is neither.
pub fn string_val(x: &Value) -> Result<Arc<[u8]>, Misuse> {
    Ok(text(x)?.map_or_else(Arc::default, Text::bytes))
}

/// The string that `x` is, and none for the unknown value.
fn text(x: &Value) -> Result<Option<&Text>, Misuse> {
    match &x.0 {
        Repr::String(text) => Ok(Some(text)),
        Repr::Unknown => Ok(None),
        Repr::Bool(_)
        | Repr::Int64(_)
        | Repr::Int(_)
        | Repr::Rat(_)
        | Repr::Float(_)
        | Repr::Complex(_) => Err(Misuse::Undefined),
    }
}

/// The length in bytes of the string that `x` is, and zero for the
/// unknown value: Go's `StringLen`. A concatenation is not joined for
/// it.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is neither.
pub fn string_len(x: &Value) -> Result<usize, Misuse> {
    Ok(text(x)?.map_or(0, Text::length))
}

/// What an operation on an integer answers for `x`: `small` for one
/// that fits 64 bits, `big` for one that does not, `unknown` for the
/// unknown value.
fn of_int<T>(x: &Value, unknown: T, small: fn(i64) -> T, big: fn(&Int) -> T) -> Result<T, Misuse> {
    match &x.0 {
        Repr::Int64(value) => Ok(small(*value)),
        Repr::Int(value) => Ok(big(value)),
        Repr::Unknown => Ok(unknown),
        Repr::Bool(_) | Repr::String(_) | Repr::Rat(_) | Repr::Float(_) | Repr::Complex(_) => {
            Err(Misuse::Undefined)
        }
    }
}

/// `x` as an `i64` and whether that is exact, and `(0, false)` for the
/// unknown value: Go's `Int64Val`. An integer that does not fit gives
/// its low bits.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer or unknown.
pub fn int64_val(x: &Value) -> Result<(i64, bool), Misuse> {
    let small = |value| (value, true);
    of_int(x, (0, false), small, |big| (big.to_i64(), false))
}

/// `x` as a `u64` and whether that is exact, and `(0, false)` for the
/// unknown value: Go's `Uint64Val`. An integer that does not fit gives
/// its low bits.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer or unknown.
pub fn uint64_val(x: &Value) -> Result<(u64, bool), Misuse> {
    let small = |value: i64| (value.cast_unsigned(), value >= 0);
    of_int(x, (0, false), small, |big| (big.to_u64(), big.is_u64()))
}

/// The bits that the absolute value of `x` takes, and zero for the
/// unknown value: Go's `BitLen`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer or unknown.
pub fn bit_len(x: &Value) -> Result<usize, Misuse> {
    let small =
        |value: i64| usize::try_from(value.unsigned_abs().bit_width()).unwrap_or(usize::MAX);
    of_int(x, 0, small, Int::bit_len)
}

/// The bytes of the absolute value of `x`, the lowest first and with
/// no zero at the end: Go's `Bytes`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer.
pub fn bytes(x: &Value) -> Result<Vec<u8>, Misuse> {
    let mut bytes: Vec<u8> = match &x.0 {
        Repr::Int64(small) => small.unsigned_abs().to_le_bytes().to_vec(),
        Repr::Int(big) => big
            .words()
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect(),
        Repr::Unknown
        | Repr::Bool(_)
        | Repr::String(_)
        | Repr::Rat(_)
        | Repr::Float(_)
        | Repr::Complex(_) => return Err(Misuse::Undefined),
    };
    let used = bytes
        .iter()
        .rposition(|&byte| byte != 0)
        .map_or(0, |at| at + 1);
    bytes.truncate(used);
    Ok(bytes)
}

/// The integer whose absolute value has `bytes`, the lowest first:
/// Go's `MakeFromBytes`.
#[must_use]
pub fn make_from_bytes(bytes: &[u8]) -> Value {
    let word = |chunk: &[u8]| {
        let mut word = [0; 8];
        for (to, &from) in word.iter_mut().zip(chunk) {
            *to = from;
        }
        u64::from_le_bytes(word)
    };
    let words: Vec<u64> = bytes.chunks(8).map(word).collect();
    make_int(Int::from_words(&words))
}

/// -1, 0 or 1 as `x` is below zero, zero or above: Go's `Sign`. A
/// complex value has zero for zero and something else otherwise, and
/// the unknown value has 1, so that it does not look like a divisor of
/// zero.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not a number or unknown.
pub fn sign(x: &Value) -> Result<i32, Misuse> {
    match &x.0 {
        Repr::Int64(small) => Ok(i32::from(*small > 0) - i32::from(*small < 0)),
        Repr::Int(big) => Ok(big.sign()),
        Repr::Rat(exact) => Ok(exact.sign()),
        Repr::Float(value) => Ok(value.sign()),
        Repr::Complex(parts) => Ok(sign(&parts.re)? | sign(&parts.im)?),
        Repr::Unknown => Ok(1),
        Repr::Bool(_) | Repr::String(_) => Err(Misuse::Undefined),
    }
}

/// The float of 512 bits nearest to an integer, a fraction or a float,
/// for the conversion to a float of a machine.
enum Number<'a> {
    Exact(Rat),
    Rounded(Float),
    Float(&'a Float),
}

/// `x` as a number to convert to a float of a machine, as Go's
/// `Float64Val` goes about each form: an integer that fits 64 bits and
/// a fraction are converted exactly, a larger integer is rounded to
/// 512 bits first.
fn number(x: &Value) -> Result<Option<Number<'_>>, Misuse> {
    match &x.0 {
        Repr::Int64(small) => Ok(Some(Number::Exact(Rat::from(*small)))),
        Repr::Int(big) => Ok(Some(Number::Rounded(Float::from_int(big, ROUNDING)))),
        Repr::Rat(exact) => Ok(Some(Number::Exact(Rat::clone(exact)))),
        Repr::Float(value) => Ok(Some(Number::Float(value))),
        Repr::Unknown => Ok(None),
        Repr::Bool(_) | Repr::String(_) | Repr::Complex(_) => Err(Misuse::Undefined),
    }
}

/// The `f32` nearest to `x` and whether it is `x` exactly, and
/// `(0, false)` for the unknown value: Go's `Float32Val`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer, a fraction, a
/// float or unknown.
pub fn float32_val(x: &Value) -> Result<(f32, bool), Misuse> {
    let exactly = |(float, accuracy)| (float, accuracy == Accuracy::Exact);
    Ok(match number(x)? {
        Some(Number::Exact(exact)) => exact.to_f32(),
        Some(Number::Rounded(value)) => exactly(value.to_f32()),
        Some(Number::Float(value)) => exactly(value.to_f32()),
        None => (0.0, false),
    })
}

/// The `f64` nearest to `x` and whether it is `x` exactly, and
/// `(0, false)` for the unknown value: Go's `Float64Val`. A value too
/// near zero gives zero.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer, a fraction, a
/// float or unknown.
pub fn float64_val(x: &Value) -> Result<(f64, bool), Misuse> {
    let exactly = |(float, accuracy)| (float, accuracy == Accuracy::Exact);
    Ok(match number(x)? {
        Some(Number::Exact(exact)) => exact.to_f64(),
        Some(Number::Rounded(value)) => exactly(value.to_f64()),
        Some(Number::Float(value)) => exactly(value.to_f64()),
        None => (0.0, false),
    })
}
