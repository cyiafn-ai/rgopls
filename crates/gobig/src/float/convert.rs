//! Floats from and to the other kinds of number, and as text.

use std::fmt::Write as _;

use super::round;
use super::{Accuracy, Float, Form, Mode, Rounding};
use crate::ieee::{self, Layout};
use crate::int::Int;
use crate::nat;
use crate::rat::Rat;

pub fn from_f64(value: f64) -> Option<Float> {
    if value.is_nan() {
        return None;
    }
    let Some(parts) = ieee::parts(value) else {
        return Some(Float::special(value.is_sign_negative(), Form::Infinite));
    };
    let digits = nat::from_word(parts.mantissa);
    Some(round::exact(
        parts.negative,
        digits,
        i64::from(parts.exponent),
    ))
}

pub fn from_rat(value: &Rat, rounding: Rounding) -> Float {
    if value.is_int() {
        return Float::from_int(value.num(), rounding);
    }
    let num = round::exact(value.sign() < 0, value.num().words().to_vec(), 0);
    let denom = round::exact(false, value.denom().words().to_vec(), 0);
    num.quo(&denom, rounding).unwrap_or_default()
}

pub fn to_f64(value: &Float) -> (f64, Accuracy) {
    let (bits, accuracy) = nearest(value, ieee::DOUBLE);
    (ieee::double(value.negative, bits), accuracy)
}

pub fn to_f32(value: &Float) -> (f32, Accuracy) {
    let (bits, accuracy) = nearest(value, ieee::SINGLE);
    (ieee::single(value.negative, bits), accuracy)
}

/// The bits of the float of `layout` nearest to the absolute value of
/// `value`, and how the float compares with `value`: Go's `Float32`
/// and `Float64`.
fn nearest(value: &Float, layout: Layout) -> (u64, Accuracy) {
    match value.form {
        Form::Zero => return (0, Accuracy::Exact),
        Form::Infinite => return (layout.infinity(), Accuracy::Exact),
        Form::Finite => {}
    }
    let toward_zero = Accuracy::of(value.negative);
    let away = Accuracy::of(!value.negative);
    let min = i64::from(layout.min_exponent());
    let full = i64::from(layout.mantissa_bits) + 1;
    // The bits of a mantissa that a float of this size has.
    let held = |exponent: i64| {
        if exponent < min {
            full - min + exponent
        } else {
            full
        }
    };
    // Go subtracts in 32 bits, so the smallest exponent of all wraps
    // around to the largest: such a number becomes an infinity, or a
    // zero where the rounding carries. The answers are Go's.
    let precision = held(i64::from(value.exponent.wrapping_sub(1)));
    if precision < 0 || precision == 0 && value.mantissa == [1 << 63] {
        // Half the smallest float or less.
        return (0, toward_zero);
    }
    if precision == 0 {
        return (1, away);
    }
    let precision = u32::try_from(precision).unwrap_or(u32::MAX);
    let (rounded, accuracy) = value.round(Rounding::new(precision, Mode::NearestEven));
    let exponent = i64::from(rounded.exponent.wrapping_sub(1));
    if rounded.is_inf() || exponent > i64::from(layout.bias()) {
        return (layout.infinity(), away);
    }
    let top = rounded.mantissa.last().copied().unwrap_or_default();
    let kept = u32::try_from(held(exponent)).unwrap_or_default();
    let mantissa = top.checked_shr(u64::BITS - kept).unwrap_or_default();
    if exponent < min {
        return (mantissa, accuracy);
    }
    let stored = (exponent + i64::from(layout.bias())).unsigned_abs();
    let fraction = mantissa & ((1 << layout.mantissa_bits) - 1);
    (stored << layout.mantissa_bits | fraction, accuracy)
}

pub fn to_int(value: &Float) -> Option<(Int, Accuracy)> {
    match value.form {
        Form::Zero => return Some((Int::default(), Accuracy::Exact)),
        Form::Infinite => return None,
        Form::Finite => {}
    }
    let accuracy = if value.is_int() {
        Accuracy::Exact
    } else {
        Accuracy::of(value.negative)
    };
    let scale = value.scale();
    let whole = if scale >= 0 {
        nat::shl(&value.mantissa, places(scale))
    } else {
        nat::shr(&value.mantissa, places(-scale))
    };
    Some((Int::from_parts(value.negative, whole), accuracy))
}

pub fn to_rat(value: &Float) -> Option<Rat> {
    match value.form {
        Form::Zero => return Some(Rat::default()),
        Form::Infinite => return None,
        Form::Finite => {}
    }
    let scale = value.scale();
    let (num, denom) = if scale >= 0 {
        (nat::shl(&value.mantissa, places(scale)), vec![1])
    } else {
        (value.mantissa.clone(), nat::shl(&[1], places(-scale)))
    };
    Some(Rat::reduced(value.negative, num, denom))
}

/// A scale as a shift count.
fn places(scale: i64) -> usize {
    usize::try_from(scale).unwrap_or(usize::MAX)
}

pub fn exact_text(value: &Float) -> String {
    let sign = if value.negative { "-" } else { "" };
    match value.form {
        Form::Zero => return format!("{sign}0"),
        Form::Infinite => return format!("{}Inf", if value.negative { "-" } else { "+" }),
        Form::Finite => {}
    }
    // Every word of a mantissa but the last may be zero, and the top
    // one has its top bit set, so each is sixteen digits.
    let mut words = value.mantissa.iter().rev();
    let digits = words
        .try_fold(String::new(), |mut digits, word| {
            write!(digits, "{word:016x}").map(|()| digits)
        })
        .unwrap_or_default();
    let digits = digits.trim_end_matches('0');
    format!("{sign}0x.{digits}p{:+}", value.exponent)
}
