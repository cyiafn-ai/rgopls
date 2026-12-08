//! Times what a type checker does with constants, and prints one line
//! per case in the form of the `stopwatch` crate. The work of a case is
//! the bits of an integer result, the length of a text, or the number
//! of the kind of any other result.
//!
//! `tools/gobench` is the same program for Go's `go/constant`, with the
//! same cases and the same output.

use std::error::Error;
use std::hint::black_box;

use goconstant::{
    Kind, Misuse, Value, binary_op, bit_len, compare, float64_val, int64_val, make_from_literal,
    make_int64, shift, string_val, to_float, to_int, unary_op,
};
use gosyntax::token::Token;
use stopwatch::report;

/// A number of 256 bits, as a type checker meets one in a hash or a
/// field modulus.
const WIDE: &str = "115792089237316195423570985008687907853269984665640564039457584007908834671663";

/// The value of `math.Pi` as Go's source writes it.
const PI: &str = "3.14159265358979323846264338327950288419716939937510582097494459";

/// The value of `math.E` as Go's source writes it.
const E: &str = "2.71828182845904523536028747135266249775724709369995957496696763";

/// The value of a literal.
fn literal(text: &str, kind: Token) -> Result<Value, Misuse> {
    make_from_literal(text.as_bytes(), kind)
}

/// The work of a result: the bits of an integer, and the number of
/// the kind of any other value. A misuse is 99.
fn work(result: Result<Value, Misuse>) -> usize {
    let Ok(value) = result else {
        return 99;
    };
    match value.kind() {
        Kind::Unknown => 0,
        Kind::Bool => 1,
        Kind::String => 2,
        Kind::Int => bit_len(&value).unwrap_or(99),
        Kind::Float => 4,
        Kind::Complex => 5,
    }
}

/// Reading a literal of each kind.
fn literals() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("literal/int", "42", Token::Int),
        ("literal/int/wide", WIDE, Token::Int),
        ("literal/float", "0.1", Token::Float),
        ("literal/float/pi", PI, Token::Float),
        ("literal/float/huge", "1e5000", Token::Float),
        ("literal/imag", "2.5i", Token::Imag),
        ("literal/char", "'\\n'", Token::Char),
        ("literal/string", "\"hello, world\\n\"", Token::String),
    ];
    for (name, text, kind) in cases {
        report(name, || work(literal(black_box(text), kind)))?;
    }
    Ok(())
}

/// The operations on integers.
fn ints() -> Result<(), Box<dyn Error>> {
    let (forty, two, seven) = (make_int64(40), make_int64(2), make_int64(7));
    let most = make_int64(i64::MAX);
    let wide = literal(WIDE, Token::Int)?;
    let binary = |x: &Value, op, y: &Value| work(binary_op(black_box(x), op, y));
    report("int/add", || binary(&forty, Token::Add, &two))?;
    report("int/add/overflow", || binary(&most, Token::Add, &two))?;
    report("int/mul", || binary(&forty, Token::Mul, &two))?;
    report("int/mul/wide", || binary(&wide, Token::Mul, &wide))?;
    report("int/quo", || binary(&seven, Token::Quo, &two))?;
    report("int/quoint", || binary(&seven, Token::QuoAssign, &two))?;
    report("int/rem/wide", || binary(&wide, Token::Rem, &most))?;
    report("int/shl", || {
        work(shift(black_box(&seven), Token::Shl, 100))
    })?;
    report("int/neg", || {
        work(unary_op(Token::Sub, black_box(&forty), 0))
    })?;
    report("int/cmp", || {
        usize::from(compare(black_box(&forty), Token::Lss, &two) == Ok(false))
    })?;
    report("int/i64", || {
        let ones = int64_val(black_box(&forty)).map_or(99, |(small, _)| small.count_ones());
        usize::try_from(ones).unwrap_or(99)
    })?;
    Ok(())
}

/// The operations on fractions, floats and complex numbers.
fn fractions() -> Result<(), Box<dyn Error>> {
    let (pi, e) = (literal(PI, Token::Float)?, literal(E, Token::Float)?);
    let huge = literal("1e5000", Token::Float)?;
    let tiny = literal("3e-5000", Token::Float)?;
    let turn = literal("2.5i", Token::Imag)?;
    let complex = binary_op(&pi, Token::Add, &turn)?;
    let binary = |x: &Value, op, y: &Value| work(binary_op(black_box(x), op, y));
    report("rat/add", || binary(&pi, Token::Add, &e))?;
    report("rat/mul", || binary(&pi, Token::Mul, &e))?;
    report("rat/square", || binary(&pi, Token::Mul, &pi))?;
    report("rat/quo", || binary(&pi, Token::Quo, &e))?;
    report("rat/cmp", || {
        usize::from(compare(black_box(&pi), Token::Lss, &e) == Ok(false))
    })?;
    report("rat/toint", || work(Ok(to_int(black_box(&pi)))))?;
    report("rat/f64", || {
        float64_val(black_box(&pi)).map_or(99, |(float, _)| usize::from(float > 3.0))
    })?;
    report("rat/string", || black_box(&pi).to_string().len())?;
    report("rat/exact", || black_box(&pi).exact_string().len())?;
    report("rat/tofloat", || work(Ok(to_float(black_box(&e)))))?;
    report("float/add", || binary(&huge, Token::Add, &huge))?;
    report("float/mul", || binary(&huge, Token::Mul, &tiny))?;
    report("float/quo", || binary(&huge, Token::Quo, &tiny))?;
    report("float/string", || black_box(&huge).to_string().len())?;
    report("complex/add", || binary(&complex, Token::Add, &turn))?;
    report("complex/mul", || binary(&complex, Token::Mul, &complex))?;
    report("complex/quo", || binary(&complex, Token::Quo, &turn))?;
    Ok(())
}

/// The operations on strings.
fn strings() -> Result<(), Box<dyn Error>> {
    let hello = literal("\"hello, \"", Token::String)?;
    let world = literal("\"world\"", Token::String)?;
    let joined = |parts: usize| {
        let mut all = hello.clone();
        for _ in 0..parts {
            all = binary_op(&all, Token::Add, &world)?;
        }
        string_val(&all).map(|bytes| bytes.len())
    };
    report("string/add", || black_box(joined(1)).unwrap_or(99))?;
    report("string/chain", || black_box(joined(1000)).unwrap_or(99))?;
    report("string/cmp", || {
        usize::from(compare(black_box(&hello), Token::Lss, &world) == Ok(true))
    })?;
    report("string/show", || black_box(&hello).to_string().len())?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    literals()?;
    ints()?;
    fractions()?;
    strings()
}
