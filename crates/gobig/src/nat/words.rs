//! The loops over the words of a number that every operation is built
//! from: Go's `arith.go`. A number is its words from the least
//! significant up, and a loop here works on slices of a fixed length
//! and says what it carries out of them.

/// Adds `addend` to `acc`, which is at least as long, and says whether
/// the sum carried out of `acc`.
pub fn add_to(acc: &mut [u64], addend: &[u64]) -> bool {
    let (low, high) = acc.split_at_mut(addend.len().min(acc.len()));
    let mut carry = false;
    for (word, &other) in low.iter_mut().zip(addend) {
        (*word, carry) = word.carrying_add(other, carry);
    }
    carry && increment(high)
}

/// Adds one to `words` and says whether the sum carried out of them.
pub fn increment(words: &mut [u64]) -> bool {
    for word in words {
        let (sum, carry) = word.overflowing_add(1);
        *word = sum;
        if !carry {
            return false;
        }
    }
    true
}

/// Subtracts `subtrahend` from `acc`, which is not the smaller number.
pub fn sub_from(acc: &mut [u64], subtrahend: &[u64]) {
    let (low, high) = acc.split_at_mut(subtrahend.len().min(acc.len()));
    let mut borrow = false;
    for (word, &other) in low.iter_mut().zip(subtrahend) {
        (*word, borrow) = word.borrowing_sub(other, borrow);
    }
    for word in high {
        if !borrow {
            break;
        }
        (*word, borrow) = word.overflowing_sub(1);
    }
}

/// Multiplies `acc` by `factor`, adds `carry`, and returns the word
/// that the product carries out of `acc`.
pub fn mul_word(acc: &mut [u64], factor: u64, mut carry: u64) -> u64 {
    for word in acc {
        (*word, carry) = word.carrying_mul(factor, carry);
    }
    carry
}

/// Adds `words` times `factor` to the low words of `acc`, which is at
/// least as long, and returns the word the sum carries out of them.
pub fn add_mul(acc: &mut [u64], words: &[u64], factor: u64) -> u64 {
    let mut carry = 0;
    for (word, &other) in acc.iter_mut().zip(words) {
        (*word, carry) = other.carrying_mul_add(factor, *word, carry);
    }
    carry
}

/// Subtracts `words` times `factor` from the low words of `acc`, which
/// is at least as long, and returns the word the difference borrows
/// from above them.
pub fn sub_mul(acc: &mut [u64], words: &[u64], factor: u64) -> u64 {
    let mut borrow = 0;
    for (word, &other) in acc.iter_mut().zip(words) {
        let (low, high) = other.carrying_mul(factor, borrow);
        let (difference, under) = word.overflowing_sub(low);
        *word = difference;
        // `high` is at most two below the largest word.
        borrow = high + u64::from(under);
    }
    borrow
}

/// Shifts `words` left by `count` bits, from 1 to 63, and returns the
/// bits shifted out at the top.
pub fn shl_bits(words: &mut [u64], count: u32) -> u64 {
    let mut carry = 0;
    for word in words {
        let shifted = *word << count | carry;
        carry = *word >> (u64::BITS - count);
        *word = shifted;
    }
    carry
}

/// Shifts `words` right by `count` bits, from 1 to 63, and returns the
/// bits shifted out at the bottom, at the top of the word.
pub fn shr_bits(words: &mut [u64], count: u32) -> u64 {
    let mut carry = 0;
    for word in words.iter_mut().rev() {
        let shifted = *word >> count | carry;
        carry = *word << (u64::BITS - count);
        *word = shifted;
    }
    carry
}

/// A divisor of one word, with what dividing by it needs: Go's
/// `divWW` and `reciprocalWord`, the division of Möller and Granlund,
/// which multiplies by a reciprocal found once instead of dividing.
#[derive(Clone, Copy, Debug)]
pub struct Divisor {
    /// The divisor, shifted left until its top bit is set.
    word: u64,
    /// How far it is shifted.
    shift: u32,
    /// The whole part of `(2^128 - 1) / word - 2^64`.
    reciprocal: u64,
}

impl Divisor {
    /// What dividing by `word` needs. `word` is not zero.
    pub fn new(word: u64) -> Self {
        let shift = word.leading_zeros();
        let word = word.unbounded_shl(shift);
        let numerator = u128::from(!word) << u64::BITS | u128::from(u64::MAX);
        let quotient = numerator.checked_div(u128::from(word)).unwrap_or_default();
        let reciprocal = u64::try_from(quotient).unwrap_or(u64::MAX);
        Self {
            word,
            shift,
            reciprocal,
        }
    }

    /// The quotient and the remainder of the two-word number `high`,
    /// `low` by the divisor. `high` is less than the divisor.
    pub fn divide(self, high: u64, low: u64) -> (u64, u64) {
        let (high, low) = if self.shift == 0 {
            (high, low)
        } else {
            let high = high << self.shift | low >> (u64::BITS - self.shift);
            (high, low << self.shift)
        };
        let (product, guess) = self.reciprocal.carrying_mul(high, 0);
        let (_, carry) = product.overflowing_add(low);
        let (guess, _) = guess.carrying_add(high, carry);
        let (below, above) = self.word.carrying_mul(guess, 0);
        let (rest, borrow) = low.overflowing_sub(below);
        let (over, _) = high.borrowing_sub(above, borrow);
        // The guess is the quotient or up to two below it.
        let (guess, rest) = if over == 0 {
            (guess, rest)
        } else {
            (guess.wrapping_add(1), rest.wrapping_sub(self.word))
        };
        if rest >= self.word {
            (guess.wrapping_add(1), (rest - self.word) >> self.shift)
        } else {
            (guess, rest >> self.shift)
        }
    }

    /// Divides `words` by the divisor in place and returns the
    /// remainder.
    pub fn divide_all(self, words: &mut [u64]) -> u64 {
        let mut rest = 0;
        for word in words.iter_mut().rev() {
            (*word, rest) = self.divide(rest, *word);
        }
        rest
    }
}
