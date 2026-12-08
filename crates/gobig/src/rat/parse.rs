//! Reading a fraction from text: Go's `Rat.SetString`.

use super::Rat;
use crate::int::Int;
use crate::nat;
use crate::scan;

/// The largest power of five, and of two, that a literal may scale
/// by. Go refuses a larger one to bound the size of the result.
const MAX_POWER_OF_FIVE: u64 = 1_000_000;
const MAX_POWER_OF_TWO: u64 = 10_000_000;

pub fn parse(text: &str) -> Option<Rat> {
    if let Some((num, denom)) = text.split_once('/') {
        return quotient(num, denom);
    }
    let scan::Literal {
        negative,
        digits,
        five,
        two,
    } = scan::literal(text)?;
    if digits.is_empty() {
        return Some(Rat::default());
    }
    if five.unsigned_abs() > MAX_POWER_OF_FIVE || two.unsigned_abs() > MAX_POWER_OF_TWO {
        return None;
    }
    let (mut num, mut denom) = (digits, vec![1]);
    let power = nat::pow(5, five.unsigned_abs());
    if five > 0 {
        num = nat::mul(&num, &power);
    } else {
        denom = power;
    }
    let places = usize::try_from(two.unsigned_abs()).ok()?;
    if two > 0 {
        num = nat::shl(&num, places);
    } else {
        denom = nat::shl(&denom, places);
    }
    Some(Rat::reduced(negative, num, denom))
}

/// The fraction of the text `num/denom`.
fn quotient(num: &str, denom: &str) -> Option<Rat> {
    let num = Int::parse(num)?;
    let mut rest = denom.as_bytes();
    let denom = nat::text::scan(&mut rest, false)?;
    if !rest.is_empty() || denom.value.is_empty() {
        return None;
    }
    let negative = num.sign() < 0;
    Some(Rat::reduced(negative, num.words().to_vec(), denom.value))
}
