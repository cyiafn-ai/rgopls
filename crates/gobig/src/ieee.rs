//! The bits of `f32` and `f64`: taking a float apart and rounding a
//! number to the nearest float, with no conversion that could lose
//! bits unseen.

/// The layout of a binary floating-point format.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// How many bits hold the mantissa, without its implicit top bit.
    pub mantissa_bits: u32,
    /// How many bits hold the exponent.
    pub exponent_bits: u32,
}

/// The layout of `f32`.
pub const SINGLE: Layout = Layout {
    mantissa_bits: 23,
    exponent_bits: 8,
};

/// The layout of `f64`.
pub const DOUBLE: Layout = Layout {
    mantissa_bits: 52,
    exponent_bits: 11,
};

impl Layout {
    /// What is added to an exponent to store it.
    pub const fn bias(self) -> i32 {
        (1 << (self.exponent_bits - 1)) - 1
    }

    /// The smallest exponent of a normal number.
    pub const fn min_exponent(self) -> i32 {
        1 - self.bias()
    }

    /// The bits of the float that is `mantissa * 2^exponent`, without
    /// the sign: infinity where that is too large, and zero where it
    /// is below half the smallest float. `mantissa` has no more bits
    /// than the float holds there, fewer below the normal numbers,
    /// which is how Go's callers of `math.Ldexp` leave it nothing to
    /// round.
    pub fn exactly(self, mantissa: u64, exponent: i32) -> u64 {
        if mantissa == 0 {
            return 0;
        }
        let top = self.mantissa_bits;
        let places = (u64::BITS - 1 - mantissa.leading_zeros()).cast_signed();
        // The mantissa with its top bit where the implicit bit is.
        let aligned = mantissa << (top.cast_signed() - places).max(0).unsigned_abs();
        let exponent = exponent.saturating_add(places);
        if exponent > self.bias() {
            return self.infinity();
        }
        if exponent >= self.min_exponent() {
            let stored = u64::from((exponent + self.bias()).unsigned_abs());
            return stored << top | aligned & ((1 << top) - 1);
        }
        // Below the normal numbers the float has fewer bits. The callers
        // have rounded to them, so what is cut off here is zeros, or
        // all of a value too small for any float.
        let lost = self.min_exponent().abs_diff(exponent);
        aligned.checked_shr(lost).unwrap_or(0)
    }

    /// The bits of infinity, without the sign.
    pub const fn infinity(self) -> u64 {
        ((1 << self.exponent_bits) - 1) << self.mantissa_bits
    }
}

/// The `f64` with the bits given and the sign.
pub fn double(negative: bool, bits: u64) -> f64 {
    f64::from_bits(bits | u64::from(negative) << 63)
}

/// The `f32` with the bits given, which fit 32 bits, and the sign.
pub fn single(negative: bool, bits: u64) -> f32 {
    let bits = u32::try_from(bits).unwrap_or_default();
    f32::from_bits(bits | u32::from(negative) << 31)
}

/// A finite `f64` taken apart: it is `mantissa * 2^exponent`, with the
/// sign.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    /// Whether the sign bit is set.
    pub negative: bool,
    /// The mantissa as an integer, with its implicit bit.
    pub mantissa: u64,
    /// The power of two that scales it.
    pub exponent: i32,
}

/// Takes `value` apart. The result is `None` for an infinity and for
/// what is not a number.
pub fn parts(value: f64) -> Option<Parts> {
    let layout = DOUBLE;
    let bits = value.to_bits();
    let fraction = bits & ((1 << layout.mantissa_bits) - 1);
    let stored = bits >> layout.mantissa_bits & ((1 << layout.exponent_bits) - 1);
    let stored = i32::try_from(stored).ok()?;
    if stored > 2 * layout.bias() {
        return None;
    }
    let (mantissa, exponent) = if stored == 0 {
        (fraction, layout.min_exponent())
    } else {
        (fraction | 1 << layout.mantissa_bits, stored - layout.bias())
    };
    Some(Parts {
        negative: value.is_sign_negative(),
        mantissa,
        exponent: exponent - layout.mantissa_bits.cast_signed(),
    })
}
