//! Binary floating-point numbers of any precision: the parts of Go's
//! `big.Float` that `go/constant` uses.

use std::cmp::Ordering;

use crate::int::Int;
use crate::nat;
use crate::rat::Rat;

mod arith;
mod convert;
mod parse;
mod round;

pub use round::{Accuracy, Mode, Rounding};

/// What kind of value a [`Float`] is: Go's `form`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    Zero,
    Finite,
    Infinite,
}

/// A binary floating-point number: a sign, a mantissa of any length
/// and an exponent, or a zero or an infinity with a sign.
///
/// A value never changes, and it is exact: it has no precision of its
/// own. Go's `Float` carries the precision and the rounding mode of
/// the results written into it; here each operation that rounds takes
/// them as a [`Rounding`].
#[derive(Clone, Debug)]
pub struct Float {
    negative: bool,
    form: Form,
    /// The value of a finite number is its mantissa, read as a
    /// fraction from 1/2 up to 1, times two to this power.
    exponent: i32,
    /// The mantissa of a finite number, in the form of `nat`, with
    /// its top bit set and no zero word at the bottom.
    mantissa: Vec<u64>,
}

impl Float {
    /// A zero or an infinity with the sign given.
    const fn special(negative: bool, form: Form) -> Self {
        Self {
            negative,
            form,
            exponent: 0,
            mantissa: Vec::new(),
        }
    }

    /// The power of two that scales the mantissa read as an integer.
    fn scale(&self) -> i64 {
        i64::from(self.exponent) - round::bits(&self.mantissa)
    }

    /// The float that is exactly `value`: Go's `SetFloat64` into a
    /// float of 53 bits or more. There is none for what is not a
    /// number, where Go panics.
    #[must_use]
    pub fn from_f64(value: f64) -> Option<Self> {
        convert::from_f64(value)
    }

    /// The float nearest to `value`: Go's `SetInt`.
    #[must_use]
    pub fn from_int(value: &Int, rounding: Rounding) -> Self {
        round::nearest(
            round::Unrounded::new(value.sign() < 0, value.words().to_vec(), 0),
            rounding,
        )
        .0
    }

    /// The float nearest to `value`: Go's `SetRat`.
    #[must_use]
    pub fn from_rat(value: &Rat, rounding: Rounding) -> Self {
        convert::from_rat(value, rounding)
    }

    /// Reads a float as Go's `SetString` does: a Go floating-point
    /// literal of any base with an optional sign, or `Inf` or `inf`
    /// with an optional sign. The whole text must be the float.
    ///
    /// A decimal literal is not rounded once from its exact value. Go
    /// scales the digits by a power of five that it computes with 64
    /// bits more than `rounding` asks for, and so does this.
    #[must_use]
    pub fn parse(text: &str, rounding: Rounding) -> Option<Self> {
        parse::parse(text, rounding)
    }

    /// The value rounded as `rounding` says: Go's `Set` into a float
    /// of that precision and mode.
    #[must_use]
    pub fn rounded(&self, rounding: Rounding) -> Self {
        self.round(rounding).0
    }

    /// The value rounded, and how the result compares with it.
    fn round(&self, rounding: Rounding) -> (Self, Accuracy) {
        if self.form != Form::Finite {
            return (self.clone(), Accuracy::Exact);
        }
        let digits = self.mantissa.clone();
        round::nearest(
            round::Unrounded::new(self.negative, digits, self.scale()),
            rounding,
        )
    }

    /// Whether the value is an infinity.
    #[must_use]
    pub fn is_inf(&self) -> bool {
        self.form == Form::Infinite
    }

    /// Whether the value is an integer. An infinity is not.
    #[must_use]
    pub fn is_int(&self) -> bool {
        match self.form {
            Form::Zero => true,
            Form::Finite => self.fraction_bits() <= 0,
            Form::Infinite => false,
        }
    }

    /// How many bits of a finite value are below the binary point.
    fn fraction_bits(&self) -> i64 {
        -self.scale() - round::count(nat::trailing_zeros(&self.mantissa))
    }

    /// -1, 0 or 1 for a value below, at or above zero. Both zeros
    /// are at zero.
    #[must_use]
    pub const fn sign(&self) -> i32 {
        match (self.form, self.negative) {
            (Form::Zero, _) => 0,
            (_, true) => -1,
            (_, false) => 1,
        }
    }

    /// Whether the value is negative or the negative zero: Go's
    /// `Signbit`.
    #[must_use]
    pub const fn is_sign_negative(&self) -> bool {
        self.negative
    }

    /// The exponent of a finite value, whose mantissa is from 1/2 up
    /// to 1, and 0 for a zero or an infinity: the result of Go's
    /// `MantExp`.
    #[must_use]
    pub const fn exponent(&self) -> i32 {
        self.exponent
    }

    /// The mantissa of a finite value, which is the value with an
    /// exponent of 0, and the value itself for a zero or an infinity:
    /// what Go's `MantExp` stores.
    #[must_use]
    pub fn mantissa(&self) -> Self {
        Self {
            exponent: 0,
            ..self.clone()
        }
    }

    /// The nearest `f32`, and how it compares with the value: Go's
    /// `Float32`.
    #[must_use]
    pub fn to_f32(&self) -> (f32, Accuracy) {
        convert::to_f32(self)
    }

    /// The nearest `f64`, and how it compares with the value: Go's
    /// `Float64`.
    #[must_use]
    pub fn to_f64(&self) -> (f64, Accuracy) {
        convert::to_f64(self)
    }

    /// The value with what is below the binary point cut off, and how
    /// that integer compares with the value: Go's `Int`. An infinity
    /// has none.
    #[must_use]
    pub fn to_int(&self) -> Option<(Int, Accuracy)> {
        convert::to_int(self)
    }

    /// The value as a fraction, which is exact: Go's `Rat`. An
    /// infinity has none.
    #[must_use]
    pub fn to_rat(&self) -> Option<Rat> {
        convert::to_rat(self)
    }

    /// `-self`.
    #[must_use]
    pub fn neg(&self) -> Self {
        Self {
            negative: !self.negative,
            ..self.clone()
        }
    }

    /// `self + other`, rounded. There is no sum of two infinities of
    /// opposite signs, where Go panics.
    #[must_use]
    pub fn add(&self, other: &Self, rounding: Rounding) -> Option<Self> {
        arith::add(self, other, other.negative, rounding)
    }

    /// `self - other`, rounded. There is no difference of two
    /// infinities of one sign, where Go panics.
    #[must_use]
    pub fn sub(&self, other: &Self, rounding: Rounding) -> Option<Self> {
        arith::add(self, other, !other.negative, rounding)
    }

    /// `self * other`, rounded. There is no product of a zero and an
    /// infinity, where Go panics.
    #[must_use]
    pub fn mul(&self, other: &Self, rounding: Rounding) -> Option<Self> {
        arith::mul(self, other, rounding)
    }

    /// `self / other`, rounded. There is no quotient of two zeros or
    /// of two infinities, where Go panics.
    #[must_use]
    pub fn quo(&self, other: &Self, rounding: Rounding) -> Option<Self> {
        arith::quo(self, other, rounding)
    }

    /// The value written exactly, as Go's `Text('p', 0)` writes it: a
    /// hexadecimal mantissa from 1/2 up to 1 and a power of two, as in
    /// `0x.cp+2` for 3.
    #[must_use]
    pub fn exact_text(&self) -> String {
        convert::exact_text(self)
    }

    /// Where the value is in the order of all values, by its sign and
    /// its form alone: Go's `ord`.
    const fn class(&self) -> i32 {
        let class = match self.form {
            Form::Zero => return 0,
            Form::Finite => 1,
            Form::Infinite => 2,
        };
        if self.negative { -class } else { class }
    }

    /// How the absolute values of two finite numbers compare.
    fn cmp_magnitude(&self, other: &Self) -> Ordering {
        let by_exponent = self.exponent.cmp(&other.exponent);
        by_exponent.then_with(|| self.mantissa.iter().rev().cmp(other.mantissa.iter().rev()))
    }
}

/// The positive zero.
impl Default for Float {
    fn default() -> Self {
        Self::special(false, Form::Zero)
    }
}

impl From<i64> for Float {
    fn from(value: i64) -> Self {
        round::exact(value < 0, nat::from_word(value.unsigned_abs()), 0)
    }
}

/// The order of Go's `Cmp`, in which the two zeros are equal.
impl Ord for Float {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_class = self.class().cmp(&other.class());
        by_class.then_with(|| match self.class() {
            1 => self.cmp_magnitude(other),
            -1 => other.cmp_magnitude(self),
            _ => Ordering::Equal,
        })
    }
}

impl PartialOrd for Float {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Float {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Float {}
