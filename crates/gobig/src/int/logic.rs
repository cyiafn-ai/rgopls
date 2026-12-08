//! The bitwise operations of [`Int`], which act on the two's
//! complement of a negative value. That of `-x` is `!(x - 1)`, so each
//! operation works on `x - 1` for a negative `x` and negates at the
//! end where the result is negative.

use super::Int;
use crate::nat::{self, bits};

/// `x - 1` for the absolute value `x` of a negative integer.
fn below(value: &Int) -> Vec<u64> {
    nat::sub_one(value.words())
}

/// The negative integer whose two's complement is `!bits`.
fn negative(bits: &[u64]) -> Int {
    Int::from_parts(true, nat::add_one(bits))
}

/// The integer that is not negative and has the bits given.
const fn positive(bits: Vec<u64>) -> Int {
    Int::from_parts(false, bits)
}

/// `x & y`.
pub fn and(x: &Int, y: &Int) -> Int {
    match (x.sign() < 0, y.sign() < 0) {
        (false, false) => positive(bits::and(x.words(), y.words())),
        (true, true) => negative(&bits::or(&below(x), &below(y))),
        (false, true) => positive(bits::and_not(x.words(), &below(y))),
        (true, false) => positive(bits::and_not(y.words(), &below(x))),
    }
}

/// `x & !y`.
pub fn and_not(x: &Int, y: &Int) -> Int {
    match (x.sign() < 0, y.sign() < 0) {
        (false, false) => positive(bits::and_not(x.words(), y.words())),
        (true, true) => positive(bits::and_not(&below(y), &below(x))),
        (false, true) => positive(bits::and(x.words(), &below(y))),
        (true, false) => negative(&bits::or(&below(x), y.words())),
    }
}

/// `x | y`.
pub fn or(x: &Int, y: &Int) -> Int {
    match (x.sign() < 0, y.sign() < 0) {
        (false, false) => positive(bits::or(x.words(), y.words())),
        (true, true) => negative(&bits::and(&below(x), &below(y))),
        (false, true) => negative(&bits::and_not(&below(y), x.words())),
        (true, false) => negative(&bits::and_not(&below(x), y.words())),
    }
}

/// `x ^ y`.
pub fn xor(x: &Int, y: &Int) -> Int {
    match (x.sign() < 0, y.sign() < 0) {
        (false, false) => positive(bits::xor(x.words(), y.words())),
        (true, true) => positive(bits::xor(&below(x), &below(y))),
        (false, true) => negative(&bits::xor(x.words(), &below(y))),
        (true, false) => negative(&bits::xor(&below(x), y.words())),
    }
}
