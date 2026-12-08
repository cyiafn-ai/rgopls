//! Division of natural numbers: Knuth's Algorithm D, as Go's
//! `divBasic` has it.

use std::cmp::Ordering;

use super::words::{self, Divisor};
use super::{cmp, from_word, shl, shr, trim};

/// The quotient and the remainder of `x` by `y`, which is not zero.
pub fn div_rem(x: &[u64], y: &[u64]) -> (Vec<u64>, Vec<u64>) {
    if cmp(x, y) == Ordering::Less {
        return (Vec::new(), x.to_vec());
    }
    if let [divisor] = *y {
        let mut quotient = x.to_vec();
        let rest = Divisor::new(divisor).divide_all(&mut quotient);
        return (trim(quotient), from_word(rest));
    }
    long_div(x, y)
}

/// The top of a divisor that is shifted until its top bit is set: what
/// guessing a word of the quotient reads.
struct Lead {
    top: u64,
    next: u64,
    by_top: Divisor,
}

/// Division by a divisor of two words or more, which is not greater
/// than `x`.
fn long_div(x: &[u64], y: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let shift = y.last().map_or(0, |top| top.leading_zeros());
    let places = usize::try_from(shift).unwrap_or_default();
    let divisor = shl(y, places);
    let &[.., next, top] = divisor.as_slice() else {
        return (Vec::new(), Vec::new());
    };
    let lead = Lead {
        top,
        next,
        by_top: Divisor::new(top),
    };
    // The dividend gets one more word at its top, for the first step.
    let mut rest = shl(x, places);
    rest.resize(x.len() + 1, 0);
    let mut quotient = vec![0; x.len() - y.len() + 1];
    for (at, digit) in quotient.iter_mut().enumerate().rev() {
        if let Some(window) = rest.get_mut(at..=at + divisor.len()) {
            *digit = step(window, &divisor, &lead);
        }
    }
    (trim(quotient), shr(&trim(rest), places))
}

/// One word of the quotient: how often `divisor` goes into `window`,
/// which is one word longer. What is left stays in `window`.
fn step(window: &mut [u64], divisor: &[u64], lead: &Lead) -> u64 {
    let &mut [.., third, second, first] = window else {
        return 0;
    };
    let digit = guess([first, second, third], lead);
    let Some((top, low)) = window.split_last_mut() else {
        return 0;
    };
    let borrow = words::sub_mul(low, divisor, digit);
    let (left, under) = top.overflowing_sub(borrow);
    *top = left;
    if !under {
        return digit;
    }
    // The guess was one too large: give one divisor back.
    let carry = words::add_to(low, divisor);
    *top = top.wrapping_add(u64::from(carry));
    digit - 1
}

/// A guess at how often the divisor goes into a window, from the top
/// three words of the window and the top two of the divisor. It is
/// right or one too large.
fn guess(window: [u64; 3], lead: &Lead) -> u64 {
    let [first, second, third] = window;
    if first == lead.top {
        return u64::MAX;
    }
    let (mut digit, mut rest) = lead.by_top.divide(first, second);
    let (mut low, mut high) = digit.carrying_mul(lead.next, 0);
    while (high, low) > (rest, third) {
        digit -= 1;
        let (sum, over) = rest.overflowing_add(lead.top);
        if over {
            break;
        }
        rest = sum;
        (low, high) = digit.carrying_mul(lead.next, 0);
    }
    digit
}
