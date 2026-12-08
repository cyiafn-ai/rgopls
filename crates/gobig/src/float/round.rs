//! Rounding: Go's `Float.round` and `setExpAndRound`. Every float is
//! made here, from a number of any length and a power of two.

use std::cmp::Ordering;

use super::{Float, Form};
use crate::nat;

/// The smallest exponent of a finite float: Go's `MinExp`. The largest,
/// Go's `MaxExp`, is the largest `i32`.
const MIN_EXPONENT: i64 = -(1 << 31);

/// How a result that does not fit its precision is rounded: three of
/// Go's `RoundingMode`s, the ones `go/constant` uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// To the nearest value, and to the one with an even mantissa
    /// when two are as near: Go's `ToNearestEven`, its default.
    #[default]
    NearestEven,
    /// Toward zero: Go's `ToZero`.
    ToZero,
    /// Away from zero: Go's `AwayFromZero`.
    AwayFromZero,
}

/// The precision and the mode that an operation rounds its result by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rounding {
    precision: u32,
    mode: Mode,
}

impl Rounding {
    /// Rounding to a mantissa of `precision` bits, which is at least
    /// one, by `mode`.
    #[must_use]
    pub const fn new(precision: u32, mode: Mode) -> Self {
        Self {
            precision: if precision == 0 { 1 } else { precision },
            mode,
        }
    }

    /// The bits of the mantissa.
    #[must_use]
    pub const fn precision(self) -> u32 {
        self.precision
    }

    /// The same mode with `more` bits more.
    pub(super) const fn wider(self, more: u32) -> Self {
        Self::new(self.precision.saturating_add(more), self.mode)
    }

    /// Whether a mantissa is rounded up, given how what was cut off
    /// below it compares with half of its last bit, and that bit.
    const fn up(self, cut: Ordering, odd: bool) -> bool {
        match (self.mode, cut) {
            (Mode::NearestEven, Ordering::Equal) => odd,
            (Mode::NearestEven, Ordering::Greater) | (Mode::AwayFromZero, _) => true,
            (Mode::NearestEven, Ordering::Less) | (Mode::ToZero, _) => false,
        }
    }
}

/// How a rounded result compares with the exact one: Go's `Accuracy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accuracy {
    /// The result is below the exact value.
    Below,
    /// The result is the exact value.
    Exact,
    /// The result is above the exact value.
    Above,
}

impl Accuracy {
    /// The accuracy of a result that is above the exact value or
    /// below it: Go's `makeAcc`.
    pub(super) const fn of(above: bool) -> Self {
        if above { Self::Above } else { Self::Below }
    }
}

/// A count of bits or words as a number to do sums with.
pub fn count(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// The bits that `words` words hold.
pub fn bits(words: &[u64]) -> i64 {
    count(words.len()).saturating_mul(64)
}

/// A number before it is rounded: `digits * 2^scale` with a sign.
/// `digits` is a number in the form of `nat`.
pub struct Unrounded {
    /// Whether the number is below zero.
    pub negative: bool,
    /// The digits, least significant word first.
    pub digits: Vec<u64>,
    /// The power of two that the digits are multiplied by.
    pub scale: i64,
    /// Whether the number is a little more than `digits` shows, by
    /// less than its last bit.
    pub inexact: bool,
}

impl Unrounded {
    /// The number that is exactly `digits * 2^scale`.
    pub const fn new(negative: bool, digits: Vec<u64>, scale: i64) -> Self {
        Self {
            negative,
            digits,
            scale,
            inexact: false,
        }
    }
}

/// The float that is exactly `digits * 2^scale`, with the sign given.
/// It is a zero or an infinity where the exponent is out of range.
pub fn exact(negative: bool, digits: Vec<u64>, scale: i64) -> Float {
    let unbounded = Rounding::new(u32::MAX, Mode::NearestEven);
    nearest(Unrounded::new(negative, digits, scale), unbounded).0
}

/// The float nearest to `value` by `rounding`, and how it compares
/// with `value`.
pub fn nearest(value: Unrounded, rounding: Rounding) -> (Float, Accuracy) {
    let Unrounded {
        negative,
        mut digits,
        scale,
        inexact,
    } = value;
    if digits.is_empty() {
        return (Float::special(negative, Form::Zero), Accuracy::Exact);
    }
    let length = nat::bit_len(&digits);
    let mut exponent = scale.saturating_add(count(length));
    if exponent < MIN_EXPONENT {
        return (Float::special(negative, Form::Zero), Accuracy::of(negative));
    }
    let precision = usize::try_from(rounding.precision).unwrap_or(usize::MAX);
    let mut accuracy = Accuracy::Exact;
    if length > precision {
        let cut = length - precision;
        let half = nat::bit(&digits, cut - 1);
        let rest = inexact || nat::sticky(&digits, cut - 1);
        digits = nat::shr_into(digits, cut);
        if half || rest {
            let up = rounding.up((half, rest).cmp(&(true, false)), nat::bit(&digits, 0));
            accuracy = Accuracy::of(up != negative);
            if up {
                digits = nat::add_into(digits, &[1]);
                exponent += i64::from(nat::bit_len(&digits) > precision);
            }
        }
    }
    let Ok(exponent) = i32::try_from(exponent) else {
        // Above the largest exponent, at once or by the rounding.
        let infinity = Float::special(negative, Form::Infinite);
        return (infinity, Accuracy::of(!negative));
    };
    let float = Float {
        negative,
        form: Form::Finite,
        exponent,
        mantissa: nat::top_aligned(digits),
    };
    (float, accuracy)
}
