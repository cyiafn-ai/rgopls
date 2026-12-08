//! The answers for the `float.` operations of the recorder.

use std::cmp::Ordering;

use super::{flag, order};
use crate::{Accuracy, Float, Int, Mode, Rat, Rounding};

/// The precision of the floats of `go/constant`.
const WIDE: Rounding = Rounding::new(512, Mode::NearestEven);

/// A float from its exact text. The text has four bits to a digit, so
/// a precision of four times its length holds it.
fn float(text: &str) -> Option<Float> {
    let precision = u32::try_from(text.len() * 4 + 64).ok()?;
    Float::parse(text, Rounding::new(precision, Mode::NearestEven))
}

/// The rounding that the first two operands name, and the rest.
fn rounding(operands: &str) -> Option<(Rounding, &str)> {
    let (precision, rest) = operands.split_once(' ')?;
    let (mode, rest) = rest.split_once(' ')?;
    let mode = match mode {
        "even" => Mode::NearestEven,
        "zero" => Mode::ToZero,
        "away" => Mode::AwayFromZero,
        _ => return None,
    };
    Some((Rounding::new(precision.parse().ok()?, mode), rest))
}

/// An accuracy as the recorder writes it.
const fn accuracy(accuracy: Accuracy) -> &'static str {
    match accuracy {
        Accuracy::Below => "<",
        Accuracy::Exact => "=",
        Accuracy::Above => ">",
    }
}

/// The answer for an operation that rounds.
fn rounded(name: &str, operands: &str) -> Option<String> {
    let (rounding, rest) = rounding(operands)?;
    let (x, y) = rest.split_once(' ').unwrap_or((rest, ""));
    let result = match name {
        "parse" => {
            return Some(
                Float::parse(rest, rounding).map_or_else(|| "!".to_owned(), |x| x.exact_text()),
            );
        }
        "add" => float(x)?.add(&float(y)?, rounding)?,
        "sub" => float(x)?.sub(&float(y)?, rounding)?,
        "mul" => float(x)?.mul(&float(y)?, rounding)?,
        "quo" => float(x)?.quo(&float(y)?, rounding)?,
        "round" => float(x)?.rounded(rounding),
        "fromint" => Float::from_int(&Int::parse(x)?, rounding),
        "fromrat" => Float::from_rat(&Rat::parse(x)?, rounding),
        _ => return None,
    };
    // The result is the float that its text names, or there is no
    // answer: one value has one form.
    let text = result.exact_text();
    (float(&text)? == result).then_some(text)
}

/// The answer for an operation on one float.
fn unary(name: &str, x: &Float) -> Option<String> {
    Some(match name {
        "neg" => x.neg().exact_text(),
        "info" => {
            let flags = [x.is_sign_negative(), x.is_inf(), x.is_int()]
                .map(flag)
                .concat();
            format!(
                "{}{flags} {} {}",
                x.sign(),
                x.exponent(),
                x.mantissa().exact_text()
            )
        }
        "int" => x.to_int().map_or_else(
            || "!".to_owned(),
            |(whole, exact)| format!("{whole} {}", accuracy(exact)),
        ),
        "rat" => x
            .to_rat()
            .map_or_else(|| "!".to_owned(), |fraction| fraction.to_string()),
        "f32" => {
            let (single, exact) = x.to_f32();
            format!("{:08x} {}", single.to_bits(), accuracy(exact))
        }
        "f64" => {
            let (double, exact) = x.to_f64();
            format!("{:016x} {}", double.to_bits(), accuracy(exact))
        }
        _ => return None,
    })
}

pub fn answer(name: &str, operands: &str) -> Option<String> {
    match name {
        "cmp" => {
            let (x, y) = operands.split_once(' ')?;
            let (x, y) = (float(x)?, float(y)?);
            let ordering = x.cmp(&y);
            // `==` says what the order says, or there is no answer.
            let agree = (x == y) == (ordering == Ordering::Equal);
            agree.then(|| order(ordering).to_string())
        }
        "fromf64" => {
            let bits = u64::from_str_radix(operands, 16).ok()?;
            Some(Float::from_f64(f64::from_bits(bits))?.exact_text())
        }
        "fromi64" => Some(Float::from(operands.parse::<i64>().ok()?).exact_text()),
        "neg" | "info" | "int" | "rat" | "f32" | "f64" => unary(name, &float(operands)?),
        _ => rounded(name, operands),
    }
}

#[test]
fn a_precision_is_one_bit_at_least() {
    let none = Rounding::new(0, Mode::ToZero);
    assert_eq!(none, Rounding::new(1, Mode::ToZero));
    assert_eq!(none.precision(), 1);
    assert_eq!(WIDE.precision(), 512);
}
