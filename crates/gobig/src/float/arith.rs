//! The four operations: Go's `Add`, `Sub`, `Mul` and `Quo`, each on
//! exact numbers and rounded once at the end.

use std::cmp::Ordering;

use super::round::{self, Unrounded, count};
use super::{Float, Form, Rounding};
use crate::nat;

/// `x` plus `y` with the sign `negative` in place of its own, which
/// makes a difference of the same code.
pub fn add(x: &Float, y: &Float, negative: bool, rounding: Rounding) -> Option<Float> {
    match (x.form, y.form) {
        (Form::Finite, Form::Finite) => Some(add_finite(x, y, negative, rounding)),
        (Form::Infinite, Form::Infinite) if x.negative != negative => None,
        (Form::Zero, Form::Zero) => Some(Float::special(x.negative && negative, Form::Zero)),
        (Form::Infinite, _) | (_, Form::Zero) => Some(x.rounded(rounding)),
        _ => Some(Float {
            negative,
            ..y.rounded(rounding)
        }),
    }
}

/// The sum of two finite numbers, where `negative` is the sign of `y`.
fn add_finite(x: &Float, y: &Float, negative: bool, rounding: Rounding) -> Float {
    if x.negative == negative {
        let ordered = if x.exponent >= y.exponent {
            [x, y]
        } else {
            [y, x]
        };
        return combine(negative, ordered, Sense::Sum, rounding);
    }
    match x.cmp_magnitude(y) {
        Ordering::Greater => combine(x.negative, [x, y], Sense::Difference, rounding),
        Ordering::Equal => Float::default(),
        Ordering::Less => combine(negative, [y, x], Sense::Difference, rounding),
    }
}

/// What `combine` does with two absolute values.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sense {
    /// It adds them.
    Sum,
    /// It takes the smaller from the larger.
    Difference,
}

/// The sum or the difference of the absolute values of `large` and
/// `small`, with the sign given. `large` has the larger exponent, and
/// in a difference the larger absolute value.
fn combine(negative: bool, [large, small]: [&Float; 2], sense: Sense, rounding: Rounding) -> Float {
    let (scale, other) = (large.scale(), small.scale());
    // With two bits more than the precision, anything below the last
    // bit of `large` only says that the result is inexact.
    let wanted =
        count(usize::try_from(rounding.precision()).unwrap_or(usize::MAX)).saturating_add(2);
    let room = (wanted - round::bits(&large.mantissa)).max(0);
    if i64::from(small.exponent) <= scale - room {
        // `small` is all below that bit. Go shifts `large` up to it
        // whatever the distance, which can be gigabytes.
        let mut digits = nat::shl(&large.mantissa, places(room));
        if sense == Sense::Difference {
            digits = nat::sub_one(&digits);
        }
        let value = Unrounded {
            inexact: true,
            ..Unrounded::new(negative, digits, scale - room)
        };
        return round::nearest(value, rounding).0;
    }
    // The one with the larger scale is shifted to the scale of the
    // other, and the result is computed in the memory of the shift.
    let digits = if scale >= other {
        let left = nat::shl(&large.mantissa, places(scale - other));
        match sense {
            Sense::Sum => nat::add_into(left, &small.mantissa),
            Sense::Difference => nat::sub_into(left, &small.mantissa),
        }
    } else {
        let right = nat::shl(&small.mantissa, places(other - scale));
        match sense {
            Sense::Sum => nat::add_into(right, &large.mantissa),
            Sense::Difference => nat::sub(&large.mantissa, &right),
        }
    };
    round::nearest(Unrounded::new(negative, digits, scale.min(other)), rounding).0
}

/// A difference of scales as a shift count.
fn places(count: i64) -> usize {
    usize::try_from(count).unwrap_or_default()
}

/// `x * y`.
pub fn mul(x: &Float, y: &Float, rounding: Rounding) -> Option<Float> {
    let negative = x.negative != y.negative;
    match (x.form, y.form) {
        (Form::Finite, Form::Finite) => {
            let digits = nat::mul(&x.mantissa, &y.mantissa);
            let scale = x.scale() + y.scale();
            Some(round::nearest(Unrounded::new(negative, digits, scale), rounding).0)
        }
        (Form::Zero, Form::Infinite) | (Form::Infinite, Form::Zero) => None,
        (Form::Infinite, _) | (_, Form::Infinite) => Some(Float::special(negative, Form::Infinite)),
        _ => Some(Float::special(negative, Form::Zero)),
    }
}

/// `x / y`.
pub fn quo(x: &Float, y: &Float, rounding: Rounding) -> Option<Float> {
    let negative = x.negative != y.negative;
    match (x.form, y.form) {
        (Form::Finite, Form::Finite) => Some(quo_finite(negative, x, y, rounding)),
        (Form::Zero, Form::Zero) | (Form::Infinite, Form::Infinite) => None,
        (Form::Zero, _) | (_, Form::Infinite) => Some(Float::special(negative, Form::Zero)),
        _ => Some(Float::special(negative, Form::Infinite)),
    }
}

/// The quotient of two finite numbers.
fn quo_finite(negative: bool, x: &Float, y: &Float, rounding: Rounding) -> Float {
    // The dividend is shifted until the quotient has a bit more than
    // the precision. That bit and whether there is a remainder are
    // all that rounding needs of the rest.
    let wanted =
        count(usize::try_from(rounding.precision()).unwrap_or(usize::MAX)).saturating_add(1);
    let room = (wanted + round::bits(&y.mantissa) - round::bits(&x.mantissa)).max(0);
    let dividend = nat::shl(&x.mantissa, places(room));
    let (quotient, rest) = nat::div_rem(&dividend, &y.mantissa);
    let scale = x.scale() - room - y.scale();
    let value = Unrounded {
        inexact: !rest.is_empty(),
        ..Unrounded::new(negative, quotient, scale)
    };
    round::nearest(value, rounding).0
}
