//! The float nearest to a fraction: Go's `quotToFloat32` and
//! `quotToFloat64`.

use super::Rat;
use crate::ieee::Layout;
use crate::nat;

/// The bits of the float of `layout` nearest to the absolute value of
/// `value`, and whether it is exactly that value.
pub fn nearest(value: &Rat, layout: Layout) -> (u64, bool) {
    let (num, denom) = (value.num().words(), value.denom().words());
    if num.is_empty() {
        return (0, true);
    }
    // The mantissa with its implicit bit, and one more bit to round by.
    let wanted = layout.mantissa_bits + 2;
    let mut exponent = bits(num) - bits(denom);
    // Scale so that the quotient has `wanted` bits, or one more.
    let scale = i64::from(wanted) - exponent;
    let places = usize::try_from(scale.unsigned_abs()).unwrap_or(usize::MAX);
    let (quotient, rest) = if scale > 0 {
        nat::div_rem(&nat::shl(num, places), denom)
    } else {
        nat::div_rem(num, &nat::shl(denom, places))
    };
    let mut mantissa = quotient.first().copied().unwrap_or_default();
    let mut inexact = !rest.is_empty();
    if mantissa >> wanted == 1 {
        inexact |= mantissa & 1 == 1;
        mantissa >>= 1;
        exponent += 1;
    }
    let min = i64::from(layout.min_exponent());
    if (min - i64::from(layout.mantissa_bits)..=min).contains(&exponent) {
        // The value is below the normal numbers: it has fewer bits.
        let lost = (min - (exponent - 1)).unsigned_abs();
        inexact |= mantissa & ((1 << lost) - 1) != 0;
        mantissa >>= lost;
        exponent = min + 1;
    }
    let mut exact = !inexact;
    if mantissa & 1 == 1 {
        exact = false;
        if inexact || mantissa & 2 != 0 {
            mantissa += 1;
            if mantissa >> wanted == 1 {
                mantissa >>= 1;
                exponent += 1;
            }
        }
    }
    let scaled = exponent - i64::from(layout.mantissa_bits) - 1;
    let scaled = i32::try_from(scaled).unwrap_or(if scaled < 0 { i32::MIN } else { i32::MAX });
    let bits = layout.exactly(mantissa >> 1, scaled);
    (bits, exact && bits != layout.infinity())
}

/// How many bits `x` has, as a number to do sums with.
fn bits(x: &[u64]) -> i64 {
    i64::try_from(nat::bit_len(x)).unwrap_or(i64::MAX)
}
