//! Times the operations a type checker does with constants, and prints
//! one line per case in the form of the `stopwatch` crate. The work of
//! a case is the bits or the bytes of its result, so that a wrong
//! answer shows up beside a fast time.
//!
//! `tools/gobench` is the same program for Go's `math/big`, with the
//! same cases and the same output.

use std::error::Error;
use std::hint::black_box;

use gobig::{Float, Int, Mode, Rat, Rounding};
use stopwatch::report;

/// A number of 256 bits, as a type checker meets one in a hash or a
/// field modulus.
const WIDE: &str = "115792089237316195423570985008687907853269984665640564039457584007908834671663";

/// A number of 127 bits.
const NARROW: &str = "170141183460469231731687303715884105727";

/// The value of `math.Pi` as Go's source writes it.
const PI: &str = "3.14159265358979323846264338327950288419716939937510582097494459";

/// The value of `math.E` as Go's source writes it.
const E: &str = "2.71828182845904523536028747135266249775724709369995957496696763";

/// A float far above the floats of a machine: `math.Pi` times ten to
/// the 5,000.
const LARGE: &str = "3.14159265358979323846264338327950288419716939937510582097494459e5000";

/// A float beside `LARGE`: `math.E` times ten to the 5,000.
const BESIDE: &str = "2.71828182845904523536028747135266249775724709369995957496696763e5000";

/// A float far below the floats of a machine.
const SMALL: &str = "2.71828182845904523536028747135266249775724709369995957496696763e-4000";

/// The numerator and the denominator of a fraction, in bits.
fn bits(value: &Rat) -> usize {
    value.num().bit_len() + value.denom().bit_len()
}

/// The cases on integers.
fn ints() -> Result<(), Box<dyn Error>> {
    let wide = Int::parse(WIDE).ok_or("WIDE")?;
    let narrow = Int::parse(NARROW).ok_or("NARROW")?;
    let square = wide.mul(&wide);
    let huge = Int::from(1_i64).shl(4096).sub(&wide);
    report("int/parse", || {
        Int::parse(black_box(WIDE)).map_or(0, |x| x.bit_len())
    })?;
    report("int/print", || black_box(&wide).to_string().len())?;
    report("int/add", || black_box(&wide).add(&narrow).bit_len())?;
    report("int/mul", || black_box(&wide).mul(&narrow).bit_len())?;
    report("int/quo", || {
        black_box(&square).quo(&narrow).map_or(0, |x| x.bit_len())
    })?;
    report("int/shl", || black_box(&wide).shl(70).bit_len())?;
    report("int/mul/4096", || black_box(&huge).mul(&huge).bit_len())?;
    report("int/quo/4096", || {
        black_box(&huge).quo(&wide).map_or(0, |x| x.bit_len())
    })?;
    Ok(())
}

/// The cases on fractions.
fn rats() -> Result<(), Box<dyn Error>> {
    let pi = Rat::parse(PI).ok_or("PI")?;
    let e = Rat::parse(E).ok_or("E")?;
    let third = Rat::new(1, 3).ok_or("third")?;
    let tenth = Rat::new(1, 10).ok_or("tenth")?;
    let wide = Int::parse(WIDE).ok_or("WIDE")?;
    let huge = Int::from(1_i64).shl(4000).sub(&wide);
    let large = Rat::from_frac(&huge, &huge.add(&wide.mul(&wide))).ok_or("large")?;
    report("rat/parse/pi", || {
        Rat::parse(black_box(PI)).map_or(0, |x| bits(&x))
    })?;
    report("rat/parse/0.1", || {
        Rat::parse(black_box("0.1")).map_or(0, |x| bits(&x))
    })?;
    report("rat/print/pi", || black_box(&pi).to_string().len())?;
    report("rat/add/small", || bits(&black_box(&third).add(&tenth)))?;
    report("rat/mul/small", || bits(&black_box(&third).mul(&tenth)))?;
    report("rat/add/pi", || bits(&black_box(&pi).add(&e)))?;
    report("rat/mul/pi", || bits(&black_box(&pi).mul(&e)))?;
    report("rat/quo/pi", || {
        black_box(&pi).quo(&e).map_or(0, |x| bits(&x))
    })?;
    report("rat/cmp/pi", || usize::from(black_box(&pi) > &e))?;
    report("rat/f64/pi", || {
        let (float, exact) = black_box(&pi).to_f64();
        usize::from(exact) + usize::from(float > 3.0)
    })?;
    report("rat/add/4000", || bits(&black_box(&large).add(&pi)))?;
    report("rat/mul/4000", || bits(&black_box(&large).mul(&large)))?;
    Ok(())
}

/// The exponent of a float without its sign.
fn scale(value: Option<Float>) -> usize {
    let exponent = value.map_or(0, |x| x.exponent().unsigned_abs());
    usize::try_from(exponent).unwrap_or(usize::MAX)
}

/// The cases on floats, at the 512 bits that `go/constant` computes
/// with.
fn floats() -> Result<(), Box<dyn Error>> {
    let rounding = Rounding::new(512, Mode::NearestEven);
    let large = Float::parse(LARGE, rounding).ok_or("LARGE")?;
    let beside = Float::parse(BESIDE, rounding).ok_or("BESIDE")?;
    let small = Float::parse(SMALL, rounding).ok_or("SMALL")?;
    let whole = Float::parse("1e400", rounding).ok_or("whole")?;
    let pi = Rat::parse(PI).ok_or("PI")?;
    let near = Float::from_rat(&pi, rounding);
    report("float/parse", || {
        scale(Float::parse(black_box(LARGE), rounding))
    })?;
    report("float/add", || {
        scale(black_box(&large).add(&beside, rounding))
    })?;
    report("float/add/far", || {
        scale(black_box(&large).add(&small, rounding))
    })?;
    report("float/mul", || {
        scale(black_box(&large).mul(&beside, rounding))
    })?;
    report("float/quo", || {
        scale(black_box(&large).quo(&small, rounding))
    })?;
    report("float/cmp", || usize::from(black_box(&large) > &beside))?;
    report("float/fromrat", || {
        scale(Some(Float::from_rat(black_box(&pi), rounding)))
    })?;
    report("float/int", || {
        let whole = black_box(&whole).to_int();
        whole.map_or(0, |(x, _)| x.bit_len())
    })?;
    report("float/f64", || {
        let (float, _) = black_box(&near).to_f64();
        usize::from(float > 3.0)
    })?;
    report("float/text", || black_box(&large).exact_text().len())?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    ints()?;
    rats()?;
    floats()
}
