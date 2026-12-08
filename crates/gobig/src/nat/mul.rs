//! Multiplication of natural numbers.
//!
//! This is the schoolbook method only. Go switches to Karatsuba's
//! above forty words; the numbers of a type checker stay below that,
//! see the `CLAUDE.md` beside this file.

use super::{longer_first, trim, words};

/// The length from which a number times itself is computed as a
/// square: Go's `basicSqrThreshold`.
const SQUARE_FROM: usize = 12;

/// `x * y`.
pub fn mul(x: &[u64], y: &[u64]) -> Vec<u64> {
    if std::ptr::eq(x, y) && x.len() >= SQUARE_FROM {
        return sqr(x);
    }
    let (long, short) = longer_first(x, y);
    let mut product = vec![0; long.len() + short.len()];
    for (at, &factor) in short.iter().enumerate() {
        let row = product.get_mut(at..).unwrap_or_default();
        let (low, high) = row.split_at_mut(long.len().min(row.len()));
        let carry = words::add_mul(low, long, factor);
        if let Some(top) = high.first_mut() {
            *top = carry;
        }
    }
    trim(product)
}

/// `x * x`, where the product of two different words is computed once
/// and counted twice: Go's `basicSqr`.
fn sqr(x: &[u64]) -> Vec<u64> {
    let mut squares = Vec::with_capacity(2 * x.len());
    let mut cross = vec![0; 2 * x.len()];
    for (at, &word) in x.iter().enumerate() {
        squares.extend(<[u64; 2]>::from(word.carrying_mul(word, 0)));
        // The products of this word and the words below it.
        let row = cross.get_mut(at..).unwrap_or_default();
        let (low, high) = row.split_at_mut(at.min(row.len()));
        let carry = words::add_mul(low, x, word);
        if let Some(top) = high.first_mut() {
            *top = carry;
        }
    }
    // Twice a sum of such products is below the square, so no bit
    // leaves at the top.
    words::shl_bits(&mut cross, 1);
    words::add_to(&mut squares, &cross);
    trim(squares)
}

/// Multiplies `x` by `factor`, which is not zero, and adds `addend`,
/// in place.
pub fn mul_add_word(x: &mut Vec<u64>, factor: u64, addend: u64) {
    let carry = words::mul_word(x, factor, addend);
    if carry != 0 {
        x.push(carry);
    }
}

/// `base` to the power `exponent`.
pub fn pow(base: u64, mut exponent: u64) -> Vec<u64> {
    let mut power = vec![1];
    let mut square = super::from_word(base);
    while exponent > 0 {
        if exponent & 1 == 1 {
            power = mul(&power, &square);
        }
        exponent >>= 1;
        if exponent > 0 {
            square = mul(&square, &square);
        }
    }
    power
}
