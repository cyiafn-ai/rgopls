//! Fractions of any size: Go's `big.Rat`.

use std::cmp::Ordering;
use std::fmt;

use crate::ieee;
use crate::int::Int;
use crate::nat;

mod float;
mod parse;

/// A quotient of two integers of any size, kept in lowest terms with
/// a denominator above zero.
///
/// A value never changes: every operation returns a new one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rat {
    num: Int,
    denom: Int,
}

impl Rat {
    /// The fraction with the sign given and the absolute values of
    /// its two parts, brought to lowest terms: Go's `norm`. `denom`
    /// is not zero.
    pub(crate) fn reduced(negative: bool, num: Vec<u64>, denom: Vec<u64>) -> Self {
        let (num, denom) = match (num.as_slice(), denom.as_slice()) {
            ([], _) | (_, [1]) => (num, vec![1]),
            _ => {
                let common = nat::gcd(&num, &denom);
                if common == [1] {
                    (num, denom)
                } else {
                    let (num, _) = nat::div_rem(&num, &common);
                    let (denom, _) = nat::div_rem(&denom, &common);
                    (num, denom)
                }
            }
        };
        Self {
            num: Int::from_parts(negative, num),
            denom: Int::from_parts(false, denom),
        }
    }

    /// The fraction `num / denom`: Go's `NewRat`. There is none with a
    /// denominator of zero, where Go panics.
    #[must_use]
    pub fn new(num: i64, denom: i64) -> Option<Self> {
        Self::from_frac(&Int::from(num), &Int::from(denom))
    }

    /// The fraction `num / denom`: Go's `SetFrac`. There is none with
    /// a denominator of zero, where Go panics.
    #[must_use]
    pub fn from_frac(num: &Int, denom: &Int) -> Option<Self> {
        if denom.sign() == 0 {
            return None;
        }
        let negative = (num.sign() < 0) != (denom.sign() < 0);
        let (num, denom) = (num.words().to_vec(), denom.words().to_vec());
        Some(Self::reduced(negative, num, denom))
    }

    /// The fraction that is exactly `value`: Go's `SetFloat64`. There
    /// is none for an infinity or for what is not a number.
    #[must_use]
    pub fn from_f64(value: f64) -> Option<Self> {
        let parts = ieee::parts(value)?;
        let num = nat::from_word(parts.mantissa);
        let places = usize::try_from(parts.exponent.unsigned_abs()).ok()?;
        Some(if parts.exponent < 0 {
            Self::reduced(parts.negative, num, nat::shl(&[1], places))
        } else {
            Self::reduced(parts.negative, nat::shl(&num, places), vec![1])
        })
    }

    /// Reads a fraction as Go's `SetString` does: either `a/b`, two
    /// integers as [`Int::parse`] reads them where `b` has no sign and
    /// is not zero, or a Go floating-point literal with an optional
    /// sign. The whole text must be the fraction.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        parse::parse(text)
    }

    /// The numerator, which carries the sign.
    #[must_use]
    pub const fn num(&self) -> &Int {
        &self.num
    }

    /// The denominator, which is above zero.
    #[must_use]
    pub const fn denom(&self) -> &Int {
        &self.denom
    }

    /// Whether the value is an integer.
    #[must_use]
    pub fn is_int(&self) -> bool {
        self.denom.words() == [1]
    }

    /// -1, 0 or 1 for a value below, at or above zero.
    #[must_use]
    pub const fn sign(&self) -> i32 {
        self.num.sign()
    }

    /// `-self`.
    #[must_use]
    pub fn neg(&self) -> Self {
        Self {
            num: self.num.neg(),
            denom: self.denom.clone(),
        }
    }

    /// `self + other`.
    #[must_use]
    pub fn add(&self, other: &Self) -> Self {
        let sum = self.num.mul(&other.denom).add(&other.num.mul(&self.denom));
        Self::over(&sum, &self.denom, &other.denom)
    }

    /// `self - other`.
    #[must_use]
    pub fn sub(&self, other: &Self) -> Self {
        let difference = self.num.mul(&other.denom).sub(&other.num.mul(&self.denom));
        Self::over(&difference, &self.denom, &other.denom)
    }

    /// `num` over the product of two denominators, in lowest terms.
    fn over(num: &Int, left: &Int, right: &Int) -> Self {
        let denom = nat::mul(left.words(), right.words());
        Self::reduced(num.sign() < 0, num.words().to_vec(), denom)
    }

    /// `self * other`.
    #[must_use]
    pub fn mul(&self, other: &Self) -> Self {
        if std::ptr::eq(self, other) {
            // The square of a fraction in lowest terms is in lowest
            // terms. Go skips the reduction for one value too.
            return Self {
                num: self.num.mul(&self.num),
                denom: self.denom.mul(&self.denom),
            };
        }
        Self::over(&self.num.mul(&other.num), &self.denom, &other.denom)
    }

    /// `self / other`. There is none by zero, where Go panics.
    #[must_use]
    pub fn quo(&self, other: &Self) -> Option<Self> {
        if other.sign() == 0 {
            return None;
        }
        let num = self.num.mul(&other.denom);
        let negative = (num.sign() < 0) != (other.sign() < 0);
        let denom = nat::mul(self.denom.words(), other.num.words());
        Some(Self::reduced(negative, num.words().to_vec(), denom))
    }

    /// The nearest `f32`, and whether it is exactly the value: Go's
    /// `Float32`. A value too large for an `f32` gives an infinity.
    #[must_use]
    pub fn to_f32(&self) -> (f32, bool) {
        let (bits, exact) = float::nearest(self, ieee::SINGLE);
        (ieee::single(self.sign() < 0, bits), exact)
    }

    /// The nearest `f64`, and whether it is exactly the value: Go's
    /// `Float64`. A value too large for an `f64` gives an infinity.
    #[must_use]
    pub fn to_f64(&self) -> (f64, bool) {
        let (bits, exact) = float::nearest(self, ieee::DOUBLE);
        (ieee::double(self.sign() < 0, bits), exact)
    }
}

/// Zero.
impl Default for Rat {
    fn default() -> Self {
        Self::from(0)
    }
}

impl From<i64> for Rat {
    fn from(value: i64) -> Self {
        Self::from(&Int::from(value))
    }
}

impl From<&Int> for Rat {
    fn from(value: &Int) -> Self {
        Self {
            num: value.clone(),
            denom: Int::from(1_u64),
        }
    }
}

impl Ord for Rat {
    fn cmp(&self, other: &Self) -> Ordering {
        let left = self.num.mul(&other.denom);
        left.cmp(&other.num.mul(&self.denom))
    }
}

impl PartialOrd for Rat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The value as `a/b`, as Go's `String` writes it: an integer is `a/1`.
impl fmt::Display for Rat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.denom)
    }
}
