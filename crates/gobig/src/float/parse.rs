//! Reading a float from text: Go's `Float.Parse` with base 0.

use super::round;
use super::{Float, Form, Mode, Rounding};
use crate::nat;
use crate::scan;

/// The powers of five that fit a word: Go's `pow5tab`.
const LAST_POWER: u64 = 27;

pub fn parse(text: &str, rounding: Rounding) -> Option<Float> {
    if let Some(negative) = infinity(text) {
        return Some(Float::special(negative, Form::Infinite));
    }
    let scan::Literal {
        negative,
        digits,
        five,
        two,
    } = scan::literal(text)?;
    if digits.is_empty() {
        return Some(Float::special(negative, Form::Zero));
    }
    let exact = round::exact(negative, digits, two);
    if exact.form != Form::Finite {
        // Go calls an exponent out of range an error here, not a zero
        // or an infinity.
        return None;
    }
    if five == 0 {
        return Some(exact.rounded(rounding));
    }
    let power = power_of_five(five.unsigned_abs(), rounding.wider(64));
    if five < 0 {
        exact.quo(&power, rounding)
    } else {
        exact.mul(&power, rounding)
    }
}

/// Whether `text` is an infinity as Go writes one, and its sign.
fn infinity(text: &str) -> Option<bool> {
    let (negative, name) = match text.as_bytes() {
        [b'+', ..] => (false, text.get(1..)?),
        [b'-', ..] => (true, text.get(1..)?),
        _ => (false, text),
    };
    (name == "Inf" || name == "inf").then_some(negative)
}

/// Five to the power `exponent`, rounded to nearest at every step as
/// Go's `pow5` rounds: the steps are part of what a literal means.
fn power_of_five(exponent: u64, rounding: Rounding) -> Float {
    let rounding = Rounding::new(rounding.precision(), Mode::NearestEven);
    let small = exponent.min(LAST_POWER);
    let mut power = round::exact(false, nat::pow(5, small), 0);
    let mut left = exponent - small;
    let wider = rounding.wider(64);
    let mut square = Float::from(5);
    while left > 0 {
        if left & 1 == 1 {
            power = power.mul(&square, rounding).unwrap_or_default();
        }
        left >>= 1;
        if left > 0 {
            square = square.mul(&square, wider).unwrap_or_default();
        }
    }
    power
}
