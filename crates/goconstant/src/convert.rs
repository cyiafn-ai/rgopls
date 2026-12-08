//! Conversions between the kinds of numbers: Go's `ToInt`, `ToFloat`
//! and `ToComplex`, and the parts of a number.

use gobig::{Accuracy, Float, Int, Mode, Rat, Rounding};

use crate::access::sign;
use crate::misuse::Misuse;
use crate::value::{
    Class, ROUNDING, Repr, Value, float, fraction, make_complex, make_int, make_int64,
    make_unknown, small_float, small_int,
};

/// The bits that `to_int` rounds away to find an integer: Go's `delta`.
const DELTA: u32 = 4;

/// `x` as an integer, or the unknown value where it is not one: Go's
/// `ToInt`. A float that is an integer but for its last few bits counts
/// as one, since those bits are the rounding errors of what made it.
#[must_use]
pub fn to_int(x: &Value) -> Value {
    match &x.0 {
        Repr::Int64(_) | Repr::Int(_) => x.clone(),
        Repr::Rat(exact) if exact.is_int() => make_int(exact.num().clone()),
        Repr::Float(value) if small_float(value) => whole(value),
        Repr::Complex(_) => {
            let re = to_float(x);
            if matches!(re.0, Repr::Rat(_) | Repr::Float(_)) {
                to_int(&re)
            } else {
                make_unknown()
            }
        }
        Repr::Unknown | Repr::Bool(_) | Repr::String(_) | Repr::Rat(_) | Repr::Float(_) => {
            make_unknown()
        }
    }
}

/// The integer that a float is, exactly or once it is rounded down or
/// up to a few bits fewer.
fn whole(value: &Float) -> Value {
    let fewer = ROUNDING.precision() - DELTA;
    let exact = |float: &Float| match float.to_int() {
        Some((int, Accuracy::Exact)) => Some(int),
        Some((_, Accuracy::Below | Accuracy::Above)) | None => None,
    };
    let nearly = || {
        let modes = [Mode::ToZero, Mode::AwayFromZero];
        let mut rounded = modes.map(|mode| Rounding::new(fewer, mode)).into_iter();
        rounded.find_map(|rounding| exact(&value.rounded(rounding)))
    };
    exact(value)
        .or_else(nearly)
        .map_or_else(make_unknown, make_int)
}

/// `x` as a fraction or a float, or the unknown value where it is not
/// one: Go's `ToFloat`.
#[must_use]
pub fn to_float(x: &Value) -> Value {
    match &x.0 {
        Repr::Int64(small) => fraction(Rat::from(*small)),
        Repr::Int(big) if small_int(big) => fraction(Rat::from(&**big)),
        Repr::Int(big) => float(Float::from_int(big, ROUNDING)),
        Repr::Rat(_) | Repr::Float(_) => x.clone(),
        Repr::Complex(parts) if sign(&parts.im) == Ok(0) => to_float(&parts.re),
        Repr::Unknown | Repr::Bool(_) | Repr::String(_) | Repr::Complex(_) => make_unknown(),
    }
}

/// `x` as a complex value, or the unknown value where it is not a
/// number: Go's `ToComplex`.
#[must_use]
pub fn to_complex(x: &Value) -> Value {
    match &x.0 {
        Repr::Int64(_) | Repr::Int(_) | Repr::Rat(_) | Repr::Float(_) => {
            make_complex(x.clone(), make_int64(0))
        }
        Repr::Complex(_) => x.clone(),
        Repr::Unknown | Repr::Bool(_) | Repr::String(_) => make_unknown(),
    }
}

/// `x * i`: Go's `MakeImag`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer, a fraction, a
/// float or unknown.
pub fn make_imag(x: &Value) -> Result<Value, Misuse> {
    match x.class() {
        Class::Unknown => Ok(x.clone()),
        Class::Real => Ok(make_complex(make_int64(0), x.clone())),
        Class::Complex(_) | Class::Other => Err(Misuse::Undefined),
    }
}

/// The real part of `x`: Go's `Real`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not a number or unknown.
pub fn real(x: &Value) -> Result<Value, Misuse> {
    match x.class() {
        Class::Unknown | Class::Real => Ok(x.clone()),
        Class::Complex(parts) => Ok(parts.re.clone()),
        Class::Other => Err(Misuse::Undefined),
    }
}

/// The imaginary part of `x`: Go's `Imag`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not a number or unknown.
pub fn imag(x: &Value) -> Result<Value, Misuse> {
    match x.class() {
        Class::Unknown => Ok(x.clone()),
        Class::Real => Ok(make_int64(0)),
        Class::Complex(parts) => Ok(parts.im.clone()),
        Class::Other => Err(Misuse::Undefined),
    }
}

/// The numerator of `x`, with its sign, or the unknown value where `x`
/// is unknown or a float too far from one to be a fraction: Go's `Num`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer, a fraction, a
/// float or unknown.
pub fn num(x: &Value) -> Result<Value, Misuse> {
    if matches!(x.0, Repr::Int64(_) | Repr::Int(_)) {
        return Ok(x.clone());
    }
    part(x, Rat::num)
}

/// The denominator of `x`, which is at least one, or the unknown value
/// as for [`num`]: Go's `Denom`.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer, a fraction, a
/// float or unknown.
pub fn denom(x: &Value) -> Result<Value, Misuse> {
    if matches!(x.0, Repr::Int64(_) | Repr::Int(_)) {
        return Ok(make_int64(1));
    }
    part(x, Rat::denom)
}

/// A part of `x` as a fraction, for what is not an integer.
fn part(x: &Value, of: fn(&Rat) -> &Int) -> Result<Value, Misuse> {
    let exact = match &x.0 {
        Repr::Rat(exact) => Some(Rat::clone(exact)),
        Repr::Float(value) if small_float(value) => value.to_rat(),
        Repr::Unknown | Repr::Float(_) => None,
        Repr::Bool(_) | Repr::String(_) | Repr::Complex(_) | Repr::Int64(_) | Repr::Int(_) => {
            return Err(Misuse::Undefined);
        }
    };
    Ok(exact.map_or_else(make_unknown, |exact| make_int(of(&exact).clone())))
}
