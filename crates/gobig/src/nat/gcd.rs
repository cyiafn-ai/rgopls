//! The greatest common divisor: Lehmer's algorithm, as Go's
//! `lehmerGCD` has it for a caller that wants no cofactors.
//!
//! Euclid's algorithm divides two long numbers at every step. Lehmer's
//! runs most steps on the top word of each and applies their combined
//! effect to the long numbers in one pass.

use std::cmp::Ordering;
use std::mem;

use super::{cmp, div_rem, from_word, words};

/// The greatest common divisor of `x` and `y`. That of zero and a
/// number is the number.
pub fn gcd(x: &[u64], y: &[u64]) -> Vec<u64> {
    if let ([left], [right]) = (x, y) {
        return from_word(gcd_word(*left, *right));
    }
    let (mut large, mut small) = (x.to_vec(), y.to_vec());
    if cmp(&large, &small) == Ordering::Less {
        mem::swap(&mut large, &mut small);
    }
    // The pair after a run of steps is written here, and the two
    // pairs change places: no step makes a new number.
    let mut next = (Vec::new(), Vec::new());
    while small.len() > 1 {
        let steps = Steps::simulate(&large, &small);
        if steps.v0 == 0 {
            euclid(&mut large, &mut small);
        } else {
            steps.apply(&large, &small, &mut next);
            mem::swap(&mut large, &mut next.0);
            mem::swap(&mut small, &mut next.1);
        }
    }
    if small.is_empty() {
        return large;
    }
    if large.len() > 1 {
        euclid(&mut large, &mut small);
    }
    match (large.first(), small.first()) {
        (Some(&left), Some(&right)) => from_word(gcd_word(left, right)),
        _ => large,
    }
}

/// Euclid's algorithm on two words.
const fn gcd_word(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        (left, right) = (right, left % right);
    }
    left
}

/// One step of Euclid's algorithm on the long numbers: the pair
/// becomes `small` and the remainder of `large` by it.
fn euclid(large: &mut Vec<u64>, small: &mut Vec<u64>) {
    let (_, rest) = div_rem(large, small);
    *large = mem::replace(small, rest);
}

/// What a run of steps of Euclid's algorithm does to a pair: it
/// becomes `u0 * large + v0 * small` and `u1 * large + v1 * small`,
/// where in each sum one term is negative. `even` says which.
struct Steps {
    u0: u64,
    u1: u64,
    v0: u64,
    v1: u64,
    even: bool,
}

impl Steps {
    /// Runs the steps that the top word of each number decides: Go's
    /// `lehmerSimulate`, with the stopping condition of Collins. Both
    /// numbers have two words or more, and `large` is not the smaller.
    fn simulate(large: &[u64], small: &[u64]) -> Self {
        let (mut a1, mut a2) = top_words(large, small);
        let mut steps = Self {
            u0: 0,
            u1: 1,
            v0: 0,
            v1: 0,
            even: false,
        };
        let (mut u2, mut v2) = (0_u64, 1_u64);
        while a2 >= v2 && a1 - a2 >= steps.v1 + v2 {
            let quotient = a1 / a2;
            (a1, a2) = (a2, a1 % a2);
            let next = steps.u1.wrapping_add(quotient.wrapping_mul(u2));
            (steps.u0, steps.u1, u2) = (steps.u1, u2, next);
            let next = steps.v1.wrapping_add(quotient.wrapping_mul(v2));
            (steps.v0, steps.v1, v2) = (steps.v1, v2, next);
            steps.even = !steps.even;
        }
        steps
    }

    /// Writes the pair after the steps to `next`: Go's `lehmerUpdate`.
    fn apply(&self, large: &[u64], small: &[u64], next: &mut (Vec<u64>, Vec<u64>)) {
        let first = [(large, self.u0), (small, self.v0)].map(Term::new);
        let second = [(small, self.v1), (large, self.u1)].map(Term::new);
        let [first, second] = if self.even {
            [first, second]
        } else {
            let [[a, b], [c, d]] = [first, second];
            [[b, a], [d, c]]
        };
        difference(&mut next.0, first);
        difference(&mut next.1, second);
    }
}

/// A number times a word.
#[derive(Clone, Copy)]
struct Term<'a> {
    words: &'a [u64],
    factor: u64,
}

impl<'a> Term<'a> {
    const fn new((words, factor): (&'a [u64], u64)) -> Self {
        Self { words, factor }
    }
}

/// Writes the first term less the second, which is not the larger, to
/// `out`. The numbers of the two terms differ in length by a word at
/// most, or `simulate` would have found no step, so the first term
/// with the word it carries is as long as the second.
fn difference(out: &mut Vec<u64>, [plus, minus]: [Term<'_>; 2]) {
    out.clear();
    out.extend_from_slice(plus.words);
    let carry = words::mul_word(out, plus.factor, 0);
    out.push(carry);
    let below = minus.words.len().min(out.len());
    let (low, high) = out.split_at_mut(below);
    let borrow = words::sub_mul(low, minus.words, minus.factor);
    words::sub_from(high, &[borrow]);
    while out.last() == Some(&0) {
        out.pop();
    }
}

/// The top 64 bits of `large`, and the bits of `small` at the same
/// place.
fn top_words(large: &[u64], small: &[u64]) -> (u64, u64) {
    let [.., below, top] = *large else {
        return (0, 0);
    };
    let shift = top.leading_zeros();
    let join =
        |high: u64, low: u64| high.unbounded_shl(shift) | low.unbounded_shr(u64::BITS - shift);
    let a1 = join(top, below);
    let a2 = match (large.len() - small.len(), small) {
        (0, &[.., low, high]) => join(high, low),
        (1, &[.., high]) => join(0, high),
        _ => 0,
    };
    (a1, a2)
}
