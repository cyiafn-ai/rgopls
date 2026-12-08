//! Integers of any size: Go's `big.Int`.

use std::cmp::Ordering;
use std::fmt;

use crate::nat;
use crate::scan;

mod logic;

/// A signed integer of any size.
///
/// A value never changes: every operation returns a new one. Go's
/// methods write into their receiver instead, to reuse its memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Int {
    /// Whether the value is below zero. Zero is not.
    negative: bool,
    /// The absolute value, as `nat` holds a number.
    magnitude: Vec<u64>,
}

impl Int {
    /// The integer with the sign and the absolute value given. Zero
    /// has no sign.
    pub(crate) const fn from_parts(negative: bool, magnitude: Vec<u64>) -> Self {
        Self {
            negative: negative && !magnitude.is_empty(),
            magnitude,
        }
    }

    /// Reads an integer as Go's `SetString(text, 0)` does: an optional
    /// sign, then a Go integer literal, where `0b`, `0o`, `0` and `0x`
    /// choose the base and `_` may separate digits. The whole text must
    /// be the integer.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut text = text.as_bytes();
        let negative = scan::sign(&mut text)?;
        let scanned = nat::text::scan(&mut text, false)?;
        text.is_empty()
            .then(|| Self::from_parts(negative, scanned.value))
    }

    /// The integer whose absolute value is `words`, from the least
    /// significant up: Go's `SetBits`. The result is not negative.
    #[must_use]
    pub fn from_words(words: &[u64]) -> Self {
        Self::from_parts(false, nat::trim(words.to_vec()))
    }

    /// The words of the absolute value, from the least significant up
    /// and with no zero word at the top: Go's `Bits`.
    #[must_use]
    pub fn words(&self) -> &[u64] {
        &self.magnitude
    }

    /// Whether the value fits an `i64`.
    #[must_use]
    pub const fn is_i64(&self) -> bool {
        match *self.magnitude.as_slice() {
            [] => true,
            [word] => {
                word <= i64::MAX.unsigned_abs() || self.negative && word == i64::MIN.unsigned_abs()
            }
            _ => false,
        }
    }

    /// The value as an `i64`. For one that does not fit, the result is
    /// the low 64 bits of the absolute value with the sign applied, as
    /// in Go.
    #[must_use]
    pub fn to_i64(&self) -> i64 {
        let low = self.to_u64().cast_signed();
        if self.negative {
            low.wrapping_neg()
        } else {
            low
        }
    }

    /// Whether the value fits a `u64`.
    #[must_use]
    pub const fn is_u64(&self) -> bool {
        !self.negative && self.magnitude.len() <= 1
    }

    /// The low 64 bits of the absolute value: the value, if it fits.
    #[must_use]
    pub fn to_u64(&self) -> u64 {
        self.magnitude.first().copied().unwrap_or_default()
    }

    /// How many bits the absolute value has. Zero has none.
    #[must_use]
    pub fn bit_len(&self) -> usize {
        nat::bit_len(&self.magnitude)
    }

    /// -1, 0 or 1 for a value below, at or above zero.
    #[must_use]
    pub const fn sign(&self) -> i32 {
        match (self.negative, self.magnitude.is_empty()) {
            (_, true) => 0,
            (true, false) => -1,
            (false, false) => 1,
        }
    }

    /// `-self`.
    #[must_use]
    pub fn neg(&self) -> Self {
        Self::from_parts(!self.negative, self.magnitude.clone())
    }

    /// `self + other`.
    #[must_use]
    pub fn add(&self, other: &Self) -> Self {
        self.sum(other, other.negative)
    }

    /// `self - other`.
    #[must_use]
    pub fn sub(&self, other: &Self) -> Self {
        self.sum(other, !other.negative)
    }

    /// `self` plus `other` with the sign `negative` in place of its own.
    fn sum(&self, other: &Self, negative: bool) -> Self {
        let (x, y) = (&self.magnitude, &other.magnitude);
        if self.negative == negative {
            return Self::from_parts(negative, nat::add(x, y));
        }
        match nat::cmp(x, y) {
            Ordering::Less => Self::from_parts(negative, nat::sub(y, x)),
            Ordering::Equal => Self::default(),
            Ordering::Greater => Self::from_parts(self.negative, nat::sub(x, y)),
        }
    }

    /// `self * other`.
    #[must_use]
    pub fn mul(&self, other: &Self) -> Self {
        let product = nat::mul(&self.magnitude, &other.magnitude);
        Self::from_parts(self.negative != other.negative, product)
    }

    /// The quotient of `self` by `other`, rounded toward zero as Go's
    /// `/` rounds: Go's `Quo`. There is none by zero, where Go panics.
    #[must_use]
    pub fn quo(&self, other: &Self) -> Option<Self> {
        let (quotient, _) = self.quo_rem(other)?;
        Some(quotient)
    }

    /// The remainder of that division, which has the sign of `self`:
    /// Go's `Rem`. There is none by zero, where Go panics.
    #[must_use]
    pub fn rem(&self, other: &Self) -> Option<Self> {
        let (_, rest) = self.quo_rem(other)?;
        Some(rest)
    }

    /// The quotient and the remainder of [`Self::quo`] and [`Self::rem`].
    #[must_use]
    pub fn quo_rem(&self, other: &Self) -> Option<(Self, Self)> {
        if other.magnitude.is_empty() {
            return None;
        }
        let (quotient, rest) = nat::div_rem(&self.magnitude, &other.magnitude);
        let quotient = Self::from_parts(self.negative != other.negative, quotient);
        Some((quotient, Self::from_parts(self.negative, rest)))
    }

    /// `self & other`, on the two's complement of a negative value, as
    /// all the bitwise operations are.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        logic::and(self, other)
    }

    /// `self & !other`.
    #[must_use]
    pub fn and_not(&self, other: &Self) -> Self {
        logic::and_not(self, other)
    }

    /// `self | other`.
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        logic::or(self, other)
    }

    /// `self ^ other`.
    #[must_use]
    pub fn xor(&self, other: &Self) -> Self {
        logic::xor(self, other)
    }

    /// `!self`, which is `-self - 1`.
    #[must_use]
    pub fn not(&self) -> Self {
        if self.negative {
            Self::from_parts(false, nat::sub_one(&self.magnitude))
        } else {
            Self::from_parts(true, nat::add_one(&self.magnitude))
        }
    }

    /// `self << count`.
    #[must_use]
    pub fn shl(&self, count: usize) -> Self {
        Self::from_parts(self.negative, nat::shl(&self.magnitude, count))
    }

    /// `self >> count`, which rounds toward negative infinity.
    #[must_use]
    pub fn shr(&self, count: usize) -> Self {
        if self.negative {
            // -x >> s is -(((x - 1) >> s) + 1).
            let shifted = nat::shr(&nat::sub_one(&self.magnitude), count);
            return Self::from_parts(true, nat::add_one(&shifted));
        }
        Self::from_parts(false, nat::shr(&self.magnitude, count))
    }
}

impl From<i64> for Int {
    fn from(value: i64) -> Self {
        Self::from_parts(value < 0, nat::from_word(value.unsigned_abs()))
    }
}

impl From<u64> for Int {
    fn from(value: u64) -> Self {
        Self::from_parts(false, nat::from_word(value))
    }
}

impl Ord for Int {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, false) => nat::cmp(&self.magnitude, &other.magnitude),
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (true, true) => nat::cmp(&other.magnitude, &self.magnitude),
        }
    }
}

impl PartialOrd for Int {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The value in decimal, as Go's `String` writes it.
impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        nat::text::write_decimal(&self.magnitude, f)
    }
}
