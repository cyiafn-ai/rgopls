//! What an operation answers where Go's panics.

use std::error::Error;
use std::fmt;

/// Why an operation has no result. Go's `go/constant` panics in these
/// cases: they are mistakes of the caller, who checks the operands
/// first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misuse {
    /// A division by zero.
    DivisionByZero,
    /// The operation is not defined for the kind of its operands, or
    /// the token is not one of its operators.
    Undefined,
}

impl fmt::Display for Misuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DivisionByZero => "division by zero",
            Self::Undefined => "the operation is not defined for its operands",
        })
    }
}

impl Error for Misuse {}
