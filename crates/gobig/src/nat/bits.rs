//! The bitwise operations on natural numbers.

use super::{longer_first, trim};

/// `x & y`.
pub fn and(x: &[u64], y: &[u64]) -> Vec<u64> {
    trim(x.iter().zip(y).map(|(left, right)| left & right).collect())
}

/// `x & !y`.
pub fn and_not(x: &[u64], y: &[u64]) -> Vec<u64> {
    let mut cleared = x.to_vec();
    for (word, other) in cleared.iter_mut().zip(y) {
        *word &= !other;
    }
    trim(cleared)
}

/// `x | y`.
pub fn or(x: &[u64], y: &[u64]) -> Vec<u64> {
    let (long, short) = longer_first(x, y);
    let mut joined = long.to_vec();
    for (word, other) in joined.iter_mut().zip(short) {
        *word |= other;
    }
    joined
}

/// `x ^ y`.
pub fn xor(x: &[u64], y: &[u64]) -> Vec<u64> {
    let (long, short) = longer_first(x, y);
    let mut mixed = long.to_vec();
    for (word, other) in mixed.iter_mut().zip(short) {
        *word ^= other;
    }
    trim(mixed)
}
