//! The operations on values: Go's `UnaryOp`, `BinaryOp`, `Shift` and
//! `Compare`.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::sync::Arc;

use gobig::{Float, Int, Rat};
use gosyntax::token::Token;

use crate::access::truth;
use crate::misuse::Misuse;
use crate::text::Text;
use crate::value::{
    Parts, ROUNDING, Repr, Value, float, fraction, make_bool, make_complex, make_float, make_int,
    make_int64, make_rat, make_unknown,
};

/// An operator of [`binary_op`] on numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arith {
    Add,
    Sub,
    Mul,
    Quo,
    /// The division that keeps integers integers: `/=` stands for it.
    QuoInt,
    Rem,
    And,
    Or,
    Xor,
    AndNot,
}

/// The tokens of the operators on numbers.
const ARITH: [(Token, Arith); 10] = [
    (Token::Add, Arith::Add),
    (Token::Sub, Arith::Sub),
    (Token::Mul, Arith::Mul),
    (Token::Quo, Arith::Quo),
    (Token::QuoAssign, Arith::QuoInt),
    (Token::Rem, Arith::Rem),
    (Token::And, Arith::And),
    (Token::Or, Arith::Or),
    (Token::Xor, Arith::Xor),
    (Token::AndNot, Arith::AndNot),
];

/// The operator that `op` is, on numbers.
fn arith(op: Token) -> Result<Arith, Misuse> {
    let found = ARITH.iter().find(|(token, _)| *token == op);
    found.map(|&(_, arith)| arith).ok_or(Misuse::Undefined)
}

/// The place of a form among the forms, from the simplest up: Go's
/// `ord`.
const fn rank(x: &Value) -> u8 {
    match x.0 {
        Repr::Unknown => 0,
        Repr::Bool(_) | Repr::String(_) => 1,
        Repr::Int64(_) => 2,
        Repr::Int(_) => 3,
        Repr::Rat(_) => 4,
        Repr::Float(_) => 5,
        Repr::Complex(_) => 6,
    }
}

/// Two operands in one form. Only one that had to change is a new
/// value: most operations are on two values of one form, and those
/// are not touched.
struct Pair<'a> {
    x: Cow<'a, Value>,
    y: Cow<'a, Value>,
}

/// `x` and `y` in one form, the simpler of the two brought up to the
/// other: Go's `match`. Where that cannot be, because one is unknown
/// or no number, both results are the simpler one.
fn matched<'a>(x: &'a Value, y: &'a Value) -> Pair<'a> {
    match rank(x).cmp(&rank(y)) {
        Ordering::Less => {
            let (x, y) = raised(x, y);
            Pair { x, y }
        }
        Ordering::Greater => {
            let (y, x) = raised(y, x);
            Pair { x, y }
        }
        Ordering::Equal => Pair {
            x: Cow::Borrowed(x),
            y: Cow::Borrowed(y),
        },
    }
}

/// `low` in the form of `high`, and `high`: Go's `match0`.
fn raised<'a>(low: &'a Value, high: &'a Value) -> (Cow<'a, Value>, Cow<'a, Value>) {
    let raised = match (&low.0, &high.0) {
        (Repr::Int64(small), Repr::Int(_)) => Value(Repr::Int(Arc::new(Int::from(*small)))),
        (Repr::Int64(small), Repr::Rat(_)) => fraction(Rat::from(*small)),
        (Repr::Int(big), Repr::Rat(_)) => fraction(Rat::from(&**big)),
        (Repr::Int64(small), Repr::Float(_)) => float(Float::from(*small)),
        (Repr::Int(big), Repr::Float(_)) => float(Float::from_int(big, ROUNDING)),
        (Repr::Rat(exact), Repr::Float(_)) => float(Float::from_rat(exact, ROUNDING)),
        (Repr::Int64(_) | Repr::Int(_) | Repr::Rat(_) | Repr::Float(_), Repr::Complex(_)) => {
            make_complex(low.clone(), make_int64(0))
        }
        _ => return (Cow::Borrowed(low), Cow::Borrowed(low)),
    };
    (Cow::Owned(raised), Cow::Borrowed(high))
}

/// `op y`: Go's `UnaryOp`. `op` is `+`, `-`, `^` or `!`. For `^` and a
/// `prec` above zero, the result is cut to `prec` bits, which is how
/// the complement of an unsigned value stays in its type.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `op` is not defined for `y`.
pub fn unary_op(op: Token, y: &Value, prec: usize) -> Result<Value, Misuse> {
    if op == Token::Add {
        let number = !matches!(y.0, Repr::Bool(_) | Repr::String(_));
        number.then(|| y.clone()).ok_or(Misuse::Undefined)
    } else if op == Token::Sub {
        negated(y)
    } else if op == Token::Xor {
        complement(y, prec)
    } else if op == Token::Not {
        Ok(truth(y)?.map_or_else(make_unknown, |truth| make_bool(!truth)))
    } else {
        Err(Misuse::Undefined)
    }
}

/// `-y`.
fn negated(y: &Value) -> Result<Value, Misuse> {
    Ok(match &y.0 {
        Repr::Unknown => y.clone(),
        Repr::Int64(small) => small
            .checked_neg()
            .map_or_else(|| make_int(Int::from(*small).neg()), make_int64),
        Repr::Int(big) => make_int(big.neg()),
        Repr::Rat(exact) => make_rat(exact.neg()),
        // Go negates into a float of 512 bits, which rounds a float
        // that `Make` was given with more.
        Repr::Float(value) => make_float(value.neg().rounded(ROUNDING)),
        Repr::Complex(parts) => make_complex(negated(&parts.re)?, negated(&parts.im)?),
        Repr::Bool(_) | Repr::String(_) => return Err(Misuse::Undefined),
    })
}

/// `^y`, cut to `prec` bits where `prec` is above zero.
fn complement(y: &Value, prec: usize) -> Result<Value, Misuse> {
    let all = match &y.0 {
        Repr::Unknown => return Ok(y.clone()),
        Repr::Int64(small) => Int::from(!*small),
        Repr::Int(big) => big.not(),
        Repr::Bool(_) | Repr::String(_) | Repr::Rat(_) | Repr::Float(_) | Repr::Complex(_) => {
            return Err(Misuse::Undefined);
        }
    };
    if prec == 0 {
        return Ok(make_int(all));
    }
    let above = Int::from(-1_i64).shl(prec);
    Ok(make_int(all.and_not(&above)))
}

/// `x op y`: Go's `BinaryOp`.
///
/// `op` is an operator on numbers, `&&` or `||` on booleans, or `+` on
/// strings; comparisons and shifts are [`compare`] and [`shift`]. `/=`
/// stands for the division that keeps two integers an integer. An
/// unknown operand gives the unknown value.
///
/// # Errors
///
/// [`Misuse::DivisionByZero`] for a division by zero, and
/// [`Misuse::Undefined`] when `op` is not defined for the operands.
pub fn binary_op(x: &Value, op: Token, y: &Value) -> Result<Value, Misuse> {
    let Pair { x, y } = matched(x, y);
    match (&x.0, &y.0) {
        (Repr::Unknown, _) => Ok(make_unknown()),
        (Repr::Bool(a), Repr::Bool(b)) if op == Token::Land => Ok(make_bool(*a && *b)),
        (Repr::Bool(a), Repr::Bool(b)) if op == Token::Lor => Ok(make_bool(*a || *b)),
        (Repr::Int64(a), Repr::Int64(b)) => small(*a, arith(op)?, *b),
        (Repr::Int(a), Repr::Int(b)) => big(a, arith(op)?, b),
        (Repr::Rat(a), Repr::Rat(b)) => exact(a, arith(op)?, b).map(make_rat),
        (Repr::Float(a), Repr::Float(b)) => rounded(a, arith(op)?, b).map(make_float),
        (Repr::Complex(a), Repr::Complex(b)) => {
            let (re, im) = complex(a, arith(op)?, b)?;
            Ok(make_complex(re, im))
        }
        (Repr::String(a), Repr::String(b)) if op == Token::Add => {
            Ok(Value(Repr::String(Arc::new(Text::sum(a, b)))))
        }
        _ => Err(Misuse::Undefined),
    }
}

/// An operation on two integers that fit 64 bits. The result is as
/// large as it needs to be.
fn small(a: i64, op: Arith, b: i64) -> Result<Value, Misuse> {
    let wide = |apply: fn(&Int, &Int) -> Int| make_int(apply(&Int::from(a), &Int::from(b)));
    let divisor = if b == 0 {
        Err(Misuse::DivisionByZero)
    } else {
        Ok(b)
    };
    Ok(match op {
        Arith::Add => a.checked_add(b).map_or_else(|| wide(Int::add), make_int64),
        Arith::Sub => a.checked_sub(b).map_or_else(|| wide(Int::sub), make_int64),
        Arith::Mul => a.checked_mul(b).map_or_else(|| wide(Int::mul), make_int64),
        Arith::Quo => make_rat(Rat::new(a, b).ok_or(Misuse::DivisionByZero)?),
        // The lowest integer by -1 is itself in Go, and its rest zero.
        Arith::QuoInt => make_int64(a.wrapping_div(divisor?)),
        Arith::Rem => make_int64(a.wrapping_rem(divisor?)),
        Arith::And => make_int64(a & b),
        Arith::Or => make_int64(a | b),
        Arith::Xor => make_int64(a ^ b),
        Arith::AndNot => make_int64(a & !b),
    })
}

/// An operation on two integers of any size.
fn big(a: &Int, op: Arith, b: &Int) -> Result<Value, Misuse> {
    let zero = Misuse::DivisionByZero;
    Ok(make_int(match op {
        Arith::Add => a.add(b),
        Arith::Sub => a.sub(b),
        Arith::Mul => a.mul(b),
        Arith::Quo => return Rat::from_frac(a, b).map(make_rat).ok_or(zero),
        Arith::QuoInt => a.quo(b).ok_or(zero)?,
        Arith::Rem => a.rem(b).ok_or(zero)?,
        Arith::And => a.and(b),
        Arith::Or => a.or(b),
        Arith::Xor => a.xor(b),
        Arith::AndNot => a.and_not(b),
    }))
}

/// An operation on two fractions.
fn exact(a: &Rat, op: Arith, b: &Rat) -> Result<Rat, Misuse> {
    match op {
        Arith::Add => Ok(a.add(b)),
        Arith::Sub => Ok(a.sub(b)),
        Arith::Mul => Ok(a.mul(b)),
        Arith::Quo => a.quo(b).ok_or(Misuse::DivisionByZero),
        Arith::QuoInt | Arith::Rem | Arith::And | Arith::Or | Arith::Xor | Arith::AndNot => {
            Err(Misuse::Undefined)
        }
    }
}

/// An operation on two floats, rounded to 512 bits. Zero by zero has
/// no result, as in Go.
fn rounded(a: &Float, op: Arith, b: &Float) -> Result<Float, Misuse> {
    let result = match op {
        Arith::Add => a.add(b, ROUNDING),
        Arith::Sub => a.sub(b, ROUNDING),
        Arith::Mul => a.mul(b, ROUNDING),
        Arith::Quo => a.quo(b, ROUNDING),
        Arith::QuoInt | Arith::Rem | Arith::And | Arith::Or | Arith::Xor | Arith::AndNot => {
            return Err(Misuse::Undefined);
        }
    };
    result.ok_or(Misuse::DivisionByZero)
}

/// `x op y` for the parts of numbers.
fn part(x: &Value, op: Arith, y: &Value) -> Result<Value, Misuse> {
    let token = ARITH.iter().find(|(_, arith)| *arith == op);
    binary_op(x, token.map_or(Token::Illegal, |&(token, _)| token), y)
}

/// The products of the parts of `a + bi` and `c + di` that their
/// product and their quotient are made of.
struct Cross {
    /// `ac`
    re_re: Value,
    /// `bd`
    im_im: Value,
    /// `bc`
    im_re: Value,
    /// `ad`
    re_im: Value,
}

impl Cross {
    fn of(x: &Parts, y: &Parts) -> Result<Self, Misuse> {
        Ok(Self {
            re_re: part(&x.re, Arith::Mul, &y.re)?,
            im_im: part(&x.im, Arith::Mul, &y.im)?,
            im_re: part(&x.im, Arith::Mul, &y.re)?,
            re_im: part(&x.re, Arith::Mul, &y.im)?,
        })
    }
}

/// The two parts of an operation on two complex values.
fn complex(x: &Parts, op: Arith, y: &Parts) -> Result<(Value, Value), Misuse> {
    match op {
        Arith::Add | Arith::Sub => Ok((part(&x.re, op, &y.re)?, part(&x.im, op, &y.im)?)),
        Arith::Mul => {
            // (ac - bd) + i(bc + ad)
            let cross = Cross::of(x, y)?;
            let re = part(&cross.re_re, Arith::Sub, &cross.im_im)?;
            Ok((re, part(&cross.im_re, Arith::Add, &cross.re_im)?))
        }
        Arith::Quo => {
            // (ac + bd)/s + i(bc - ad)/s, where s is cc + dd
            let cross = Cross::of(x, y)?;
            let squares = [&y.re, &y.im].map(|side| part(side, Arith::Mul, side));
            let [re_squared, im_squared] = squares;
            let size = part(&re_squared?, Arith::Add, &im_squared?)?;
            let re = part(&cross.re_re, Arith::Add, &cross.im_im)?;
            let im = part(&cross.im_re, Arith::Sub, &cross.re_im)?;
            Ok((part(&re, Arith::Quo, &size)?, part(&im, Arith::Quo, &size)?))
        }
        Arith::QuoInt | Arith::Rem | Arith::And | Arith::Or | Arith::Xor | Arith::AndNot => {
            Err(Misuse::Undefined)
        }
    }
}

/// `x << count` or `x >> count` for an integer: Go's `Shift`. The
/// unknown value stays unknown.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `x` is not an integer or unknown, or
/// `op` is neither shift and `count` is not zero.
pub fn shift(x: &Value, op: Token, count: usize) -> Result<Value, Misuse> {
    let left = if op == Token::Shl {
        Ok(true)
    } else if op == Token::Shr {
        Ok(false)
    } else {
        Err(Misuse::Undefined)
    };
    match &x.0 {
        Repr::Unknown => Ok(x.clone()),
        Repr::Int64(_) | Repr::Int(_) if count == 0 => Ok(x.clone()),
        Repr::Int64(small) if left? => Ok(make_int(Int::from(*small).shl(count))),
        Repr::Int64(small) => {
            let places = u32::try_from(count).ok();
            let shifted = places.and_then(|places| small.checked_shr(places));
            Ok(make_int64(shifted.unwrap_or(if *small < 0 {
                -1
            } else {
                0
            })))
        }
        Repr::Int(big) if left? => Ok(make_int(big.shl(count))),
        Repr::Int(big) => Ok(make_int(big.shr(count))),
        Repr::Bool(_) | Repr::String(_) | Repr::Rat(_) | Repr::Float(_) | Repr::Complex(_) => {
            Err(Misuse::Undefined)
        }
    }
}

/// A comparison operator.
#[derive(Clone, Copy)]
enum Order {
    Eql,
    Neq,
    Lss,
    Leq,
    Gtr,
    Geq,
}

impl Order {
    /// The operator that `op` is.
    fn of(op: Token) -> Result<Self, Misuse> {
        const ORDERS: [(Token, Order); 6] = [
            (Token::Eql, Order::Eql),
            (Token::Neq, Order::Neq),
            (Token::Lss, Order::Lss),
            (Token::Leq, Order::Leq),
            (Token::Gtr, Order::Gtr),
            (Token::Geq, Order::Geq),
        ];
        let found = ORDERS.iter().find(|(token, _)| *token == op);
        found.map(|&(_, order)| order).ok_or(Misuse::Undefined)
    }

    /// Whether the comparison holds for two values in `ordering`.
    fn holds(self, ordering: Ordering) -> bool {
        match self {
            Self::Eql => ordering == Ordering::Equal,
            Self::Neq => ordering != Ordering::Equal,
            Self::Lss => ordering == Ordering::Less,
            Self::Leq => ordering != Ordering::Greater,
            Self::Gtr => ordering == Ordering::Greater,
            Self::Geq => ordering != Ordering::Less,
        }
    }

    /// Whether the comparison holds for two values that have no order
    /// and are the `same` or not.
    const fn holds_unordered(self, same: bool) -> Result<bool, Misuse> {
        match self {
            Self::Eql => Ok(same),
            Self::Neq => Ok(!same),
            Self::Lss | Self::Leq | Self::Gtr | Self::Geq => Err(Misuse::Undefined),
        }
    }
}

/// Whether `x op y` holds: Go's `Compare`. `op` is one of the six
/// comparisons, and only `==` and `!=` for booleans and complex
/// values. A comparison with the unknown value does not hold.
///
/// # Errors
///
/// [`Misuse::Undefined`] when `op` is not defined for the operands.
pub fn compare(x: &Value, op: Token, y: &Value) -> Result<bool, Misuse> {
    let Pair { x, y } = matched(x, y);
    let ordering = match (&x.0, &y.0) {
        (Repr::Unknown, _) => return Ok(false),
        (Repr::Bool(a), Repr::Bool(b)) => return Order::of(op)?.holds_unordered(a == b),
        (Repr::Complex(a), Repr::Complex(b)) => {
            let same = compare(&a.re, Token::Eql, &b.re)? && compare(&a.im, Token::Eql, &b.im)?;
            return Order::of(op)?.holds_unordered(same);
        }
        (Repr::Int64(a), Repr::Int64(b)) => a.cmp(b),
        (Repr::Int(a), Repr::Int(b)) => a.cmp(b),
        (Repr::Rat(a), Repr::Rat(b)) => a.cmp(b),
        (Repr::Float(a), Repr::Float(b)) => a.cmp(b),
        (Repr::String(a), Repr::String(b)) => a.bytes().cmp(&b.bytes()),
        _ => return Err(Misuse::Undefined),
    };
    Ok(Order::of(op)?.holds(ordering))
}
