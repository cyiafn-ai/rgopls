//! The answers for the `int.` operations of the recorder, and the
//! tests of [`Int`] that a record cannot show.

use super::{flag, order};
use crate::Int;

/// The two integers of `operands`.
fn pair(operands: &str) -> Option<(Int, Int)> {
    let (x, y) = operands.split_once(' ')?;
    Some((Int::parse(x)?, Int::parse(y)?))
}

/// The answer for an operation on two integers.
fn binary(name: &str, x: &Int, y: &Int) -> Option<Int> {
    Some(match name {
        "add" => x.add(y),
        "sub" => x.sub(y),
        "mul" => x.mul(y),
        "quo" => x.quo(y)?,
        "rem" => x.rem(y)?,
        "and" => x.and(y),
        "andnot" => x.and_not(y),
        "or" => x.or(y),
        "xor" => x.xor(y),
        "cmp" => Int::from(order(x.cmp(y))),
        _ => return None,
    })
}

/// The answer for an operation on one integer.
fn unary(name: &str, x: &Int) -> Option<String> {
    Some(match name {
        "neg" => x.neg().to_string(),
        "not" => x.not().to_string(),
        "sqr" => x.mul(x).to_string(),
        "sign" => x.sign().to_string(),
        "bitlen" => x.bit_len().to_string(),
        "i64" => format!("{} {}", flag(x.is_i64()), x.to_i64()),
        "u64" => format!("{} {}", flag(x.is_u64()), x.to_u64()),
        "words" => {
            let words: Vec<_> = x.words().iter().map(|word| format!("{word:x}")).collect();
            words.join(",")
        }
        _ => return None,
    })
}

/// The answer for an operation that makes an integer from something
/// else.
fn make(name: &str, operands: &str) -> Option<Int> {
    Some(match name {
        "fromi64" => Int::from(operands.parse::<i64>().ok()?),
        "fromu64" => Int::from(operands.parse::<u64>().ok()?),
        "fromwords" => {
            let words = operands.split(',').filter(|word| !word.is_empty());
            let words: Result<Vec<_>, _> =
                words.map(|word| u64::from_str_radix(word, 16)).collect();
            Int::from_words(&words.ok()?)
        }
        _ => {
            let (x, count) = operands.split_once(' ')?;
            let (x, count) = (Int::parse(x)?, count.parse().ok()?);
            if name == "shl" {
                x.shl(count)
            } else {
                x.shr(count)
            }
        }
    })
}

pub fn answer(name: &str, operands: &str) -> Option<String> {
    if name == "parse" {
        return Some(Int::parse(operands).map_or_else(|| "!".to_owned(), |x| x.to_string()));
    }
    if name.starts_with("from") || name.starts_with("sh") {
        return make(name, operands).map(|x| x.to_string());
    }
    if let Some((x, y)) = pair(operands) {
        return binary(name, &x, &y).map(|x| x.to_string());
    }
    unary(name, &Int::parse(operands)?)
}
