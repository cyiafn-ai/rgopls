//! Numbers of any size as Go computes them: a port of the parts of
//! Go's `math/big` that the constants of a Go program need.
//!
//! [`Int`] is an integer, [`Rat`] a fraction and [`Float`] a binary
//! floating-point number. The Go type checker
//! evaluates every constant expression exactly with them, so what they
//! answer must be what Go answers, to the last digit.

mod float;
mod ieee;
mod int;
mod nat;
mod rat;
mod scan;

#[cfg(test)]
mod tests;

pub use float::{Accuracy, Float, Mode, Rounding};
pub use int::Int;
pub use rat::Rat;
