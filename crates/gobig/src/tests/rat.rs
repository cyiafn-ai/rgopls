//! The answers for the `rat.` operations of the recorder, and the
//! tests of [`Rat`] that a record cannot show.

use super::{flag, order};
use crate::{Int, Rat};

/// The answer for an operation on two fractions.
fn binary(name: &str, x: &Rat, y: &Rat) -> Option<Rat> {
    Some(match name {
        "add" => x.add(y),
        "sub" => x.sub(y),
        "mul" => x.mul(y),
        "quo" => x.quo(y)?,
        "cmp" => Rat::from(order(x.cmp(y))),
        _ => return None,
    })
}

/// The answer for an operation on one fraction.
fn unary(name: &str, x: &Rat) -> Option<String> {
    Some(match name {
        "neg" => x.neg().to_string(),
        "sqr" => x.mul(x).to_string(),
        "sign" => x.sign().to_string(),
        "parts" => format!("{} {} {}", x.num(), x.denom(), flag(x.is_int())),
        "f32" => {
            let (float, exact) = x.to_f32();
            format!("{:08x} {}", float.to_bits(), flag(exact))
        }
        "f64" => {
            let (float, exact) = x.to_f64();
            format!("{:016x} {}", float.to_bits(), flag(exact))
        }
        _ => return None,
    })
}

/// The answer for an operation that makes a fraction from something
/// else. Where Go refuses, the answer is `!`.
fn make(name: &str, operands: &str) -> Option<String> {
    let (x, y) = operands.split_once(' ').unwrap_or((operands, ""));
    let made = match name {
        "parse" => Rat::parse(operands),
        "reads" => return Some(flag(Rat::parse(operands).is_some()).to_owned()),
        "fromf64" => Rat::from_f64(f64::from_bits(u64::from_str_radix(x, 16).ok()?)),
        "new" => return Some(Rat::new(x.parse().ok()?, y.parse().ok()?)?.to_string()),
        "frac" => return Some(Rat::from_frac(&Int::parse(x)?, &Int::parse(y)?)?.to_string()),
        _ => Some(Rat::from(&Int::parse(x)?)),
    };
    Some(made.map_or_else(|| "!".to_owned(), |x| x.to_string()))
}

pub fn answer(name: &str, operands: &str) -> Option<String> {
    if matches!(
        name,
        "parse" | "reads" | "fromf64" | "new" | "frac" | "fromint"
    ) {
        return make(name, operands);
    }
    if let Some((x, y)) = operands.split_once(' ') {
        return binary(name, &Rat::parse(x)?, &Rat::parse(y)?).map(|x| x.to_string());
    }
    unary(name, &Rat::parse(operands)?)
}
