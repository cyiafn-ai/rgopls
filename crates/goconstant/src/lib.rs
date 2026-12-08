//! The values of Go constants and the operations on them: a port of Go's
//! `go/constant`.
//!
//! The type checker computes every constant expression of a program
//! through these functions, so each gives the value Go's gives: an
//! integer of any size, a fraction while it is small enough and a float
//! of 512 bits beyond that, a complex number of two such parts, a
//! boolean or a string. [`make_unknown`] is the value of an expression
//! that has an error, and an operation on it is unknown again.
//!
//! The functions have the names of Go's, and where Go panics they
//! return a [`Misuse`].

mod access;
mod convert;
mod literal;
mod misuse;
mod ops;
mod show;
#[cfg(test)]
mod tests;
mod text;
mod value;

pub use access::{
    bit_len, bool_val, bytes, float32_val, float64_val, int64_val, make_from_bytes, sign,
    string_len, string_val, uint64_val,
};
pub use convert::{denom, imag, make_imag, num, real, to_complex, to_float, to_int};
pub use literal::make_from_literal;
pub use misuse::Misuse;
pub use ops::{binary_op, compare, shift, unary_op};
pub use value::{
    Kind, Val, Value, make_bool, make_float64, make_int64, make_string, make_uint64, make_unknown,
};
