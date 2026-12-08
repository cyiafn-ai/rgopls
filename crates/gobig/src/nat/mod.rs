//! Natural numbers: Go's `nat`. A number is a slice of words from the
//! least significant up with no zero word at the top, so zero is the
//! empty slice. Every function takes numbers in that form and returns
//! them in it.

use std::cmp::Ordering;

pub mod bits;
mod div;
mod gcd;
mod mul;
pub mod text;
mod words;

pub use div::div_rem;
pub use gcd::gcd;
pub use mul::{mul, mul_add_word, pow};
pub use words::Divisor;

/// The bits of a word, as a count of bits in a number.
pub const WORD_BITS: usize = 64;

/// `words` without the zero words at its top.
pub fn trim(mut words: Vec<u64>) -> Vec<u64> {
    let zeros = words.iter().rev().take_while(|&&word| word == 0).count();
    words.truncate(words.len() - zeros);
    words
}

/// The number that is the one word `word`.
pub fn from_word(word: u64) -> Vec<u64> {
    if word == 0 { Vec::new() } else { vec![word] }
}

/// How `x` and `y` compare.
pub fn cmp(x: &[u64], y: &[u64]) -> Ordering {
    let by_length = x.len().cmp(&y.len());
    by_length.then_with(|| x.iter().rev().cmp(y.iter().rev()))
}

/// `x` and `y` with the longer one first.
pub const fn longer_first<'a>(x: &'a [u64], y: &'a [u64]) -> (&'a [u64], &'a [u64]) {
    if x.len() >= y.len() { (x, y) } else { (y, x) }
}

/// `x + y`.
pub fn add(x: &[u64], y: &[u64]) -> Vec<u64> {
    let (long, short) = longer_first(x, y);
    let mut sum = Vec::with_capacity(long.len() + 1);
    sum.extend_from_slice(long);
    add_into(sum, short)
}

/// `x + y` in the memory of `x`.
pub fn add_into(mut x: Vec<u64>, y: &[u64]) -> Vec<u64> {
    if x.len() < y.len() {
        x.resize(y.len(), 0);
    }
    if words::add_to(&mut x, y) {
        x.push(1);
    }
    x
}

/// `x + 1`.
pub fn add_one(x: &[u64]) -> Vec<u64> {
    add(x, &[1])
}

/// `x - y`, where `y` is not greater than `x`.
pub fn sub(x: &[u64], y: &[u64]) -> Vec<u64> {
    sub_into(x.to_vec(), y)
}

/// `x - y` in the memory of `x`, where `y` is not greater than `x`.
pub fn sub_into(mut x: Vec<u64>, y: &[u64]) -> Vec<u64> {
    words::sub_from(&mut x, y);
    trim(x)
}

/// `x - 1`, where `x` is not zero.
pub fn sub_one(x: &[u64]) -> Vec<u64> {
    sub(x, &[1])
}

/// How many bits `x` has: the position of its top bit, plus one.
pub fn bit_len(x: &[u64]) -> usize {
    x.last()
        .map_or(0, |top| x.len() * WORD_BITS - zeros(top.leading_zeros()))
}

/// How many zero bits `x` ends in. Zero ends in none.
pub fn trailing_zeros(x: &[u64]) -> usize {
    let words = x.iter().take_while(|&&word| word == 0).count();
    x.get(words)
        .map_or(0, |word| words * WORD_BITS + zeros(word.trailing_zeros()))
}

/// A count of the zero bits of one word, as a count of bits in a number.
fn zeros(count: u32) -> usize {
    usize::try_from(count).unwrap_or(WORD_BITS)
}

/// A shift count split into whole words and the bits left over.
fn split_shift(count: usize) -> (usize, u32) {
    let bits = u32::try_from(count % WORD_BITS).unwrap_or_default();
    (count / WORD_BITS, bits)
}

/// `x` shifted left by `count` bits.
pub fn shl(x: &[u64], count: usize) -> Vec<u64> {
    if x.is_empty() {
        return Vec::new();
    }
    let (whole, bits) = split_shift(count);
    let mut shifted = Vec::with_capacity(whole + x.len() + 1);
    shifted.resize(whole, 0);
    shifted.extend_from_slice(x);
    if bits != 0 {
        let low = shifted.get_mut(whole..).unwrap_or_default();
        let carry = words::shl_bits(low, bits);
        if carry != 0 {
            shifted.push(carry);
        }
    }
    shifted
}

/// `x` shifted right by `count` bits.
pub fn shr(x: &[u64], count: usize) -> Vec<u64> {
    let (whole, bits) = split_shift(count);
    shr_bits(x.get(whole..).unwrap_or_default().to_vec(), bits)
}

/// `x` shifted right by `count` bits, in the memory of `x`.
pub fn shr_into(mut x: Vec<u64>, count: usize) -> Vec<u64> {
    let (whole, bits) = split_shift(count);
    drop(x.drain(..whole.min(x.len())));
    shr_bits(x, bits)
}

/// `x` shifted right by less than a word.
fn shr_bits(mut x: Vec<u64>, bits: u32) -> Vec<u64> {
    if bits != 0 {
        words::shr_bits(&mut x, bits);
    }
    trim(x)
}

/// `x` shifted left until the top bit of its top word is set, and
/// without the zero words at its bottom, in the memory of `x`: the
/// mantissa of a float.
pub fn top_aligned(mut x: Vec<u64>) -> Vec<u64> {
    let shift = x.last().map_or(0, |top| top.leading_zeros());
    if shift != 0 {
        // The top word has the room for what the others pass up.
        words::shl_bits(&mut x, shift);
    }
    let zeros = x.iter().take_while(|&&word| word == 0).count();
    drop(x.drain(..zeros));
    x
}

/// Whether bit `at` of `x` is set.
pub fn bit(x: &[u64], at: usize) -> bool {
    let (whole, bits) = split_shift(at);
    x.get(whole).is_some_and(|word| word >> bits & 1 == 1)
}

/// Whether any bit of `x` below bit `at` is set: Go's `sticky`.
pub fn sticky(x: &[u64], at: usize) -> bool {
    trailing_zeros(x) < at.min(bit_len(x))
}
