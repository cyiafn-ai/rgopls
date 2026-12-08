//! A value as text: Go's `String` and `ExactString`.

use std::f64::consts::LOG10_2;
use std::fmt;

use gobig::Float;
use gosyntax::literal::{format_float, quote_bytes};

use crate::value::{ROUNDING, Repr, Value};

/// The most characters that a string is shown in, quotes included:
/// Go's `maxLen`.
const MAX_LEN: usize = 72;

impl fmt::Display for Value {
    /// The short text of the value: Go's `String`. A fraction or a
    /// float is in six digits, and a long string is cut.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Unknown => f.write_str("unknown"),
            Repr::Bool(truth) => write!(f, "{truth}"),
            Repr::String(text) => f.write_str(&cut(quote_bytes(&text.bytes()))),
            Repr::Int64(small) => write!(f, "{small}"),
            Repr::Int(big) => write!(f, "{big}"),
            Repr::Rat(exact) => f.write_str(&approximate(&Float::from_rat(exact, ROUNDING))),
            Repr::Float(value) => f.write_str(&approximate(value)),
            Repr::Complex(parts) => write!(f, "({} + {}i)", parts.re, parts.im),
        }
    }
}

/// The exact text of `x`: Go's `ExactString`.
pub fn exact(x: &Value) -> String {
    match &x.0 {
        Repr::String(text) => quote_bytes(&text.bytes()),
        Repr::Rat(exact) if exact.is_int() => exact.num().to_string(),
        Repr::Rat(exact) => exact.to_string(),
        Repr::Float(value) => value.exact_text(),
        Repr::Complex(parts) => format!("({} + {}i)", exact(&parts.re), exact(&parts.im)),
        Repr::Unknown | Repr::Bool(_) | Repr::Int64(_) | Repr::Int(_) => x.to_string(),
    }
}

/// A quoted string, cut to `MAX_LEN` characters with three dots in
/// place of its end where it is longer.
fn cut(quoted: String) -> String {
    if quoted.chars().count() <= MAX_LEN {
        return quoted;
    }
    let kept = quoted.chars().take(MAX_LEN - 3);
    kept.chain("...".chars()).collect()
}

/// A float in six digits: Go's `floatVal.String`.
fn approximate(value: &Float) -> String {
    let (near, _) = value.to_f64();
    if (value.sign() == 0) == (near == 0.0) && near.is_finite() {
        let text = format_float(near, Some(6));
        if !value.is_int() && !text.contains('.') {
            // Six digits make it look like an integer: show them all
            // (golang.org/issue/56220).
            return format_float(near, None);
        }
        return text;
    }
    // Out of the range of `f64`: the mantissa and the exponent apart,
    // and the power of two as a power of ten by logarithm. The last
    // digit is not exact, in Go either.
    let (mut mantissa, _) = value.mantissa().to_f64();
    let power = f64::from(value.exponent()) * LOG10_2;
    let mut tens = whole(power);
    mantissa *= 10_f64.powf(power - f64::from(tens));
    if mantissa.abs() < 0.999_999_5 {
        // Rounded to six digits, the mantissa must stay below ten.
        mantissa *= 10.0;
        tens -= 1;
    }
    // Go also divides a mantissa of ten or more by ten. There is none:
    // the mantissa of the float is below one, and the power of ten it
    // is multiplied by is below ten by more than rounding can add,
    // since its exponent is a multiple of a ten-millionth at the least.
    format!("{}e{tens:+}", format_float(mantissa, Some(6)))
}

/// The whole part of a float that is within the exponents of a float.
fn whole(value: f64) -> i32 {
    let whole = Float::from_f64(value).and_then(|value| value.to_int());
    whole.map_or(0, |(int, _)| {
        i32::try_from(int.to_i64()).unwrap_or_default()
    })
}
