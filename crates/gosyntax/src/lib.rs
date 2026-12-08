//! The Go front end of the language server: tokens, the scanner, and the
//! decoding and quoting of literals.
//!
//! Each module follows its Go counterpart token for token and message for
//! message: [`token`] is `go/token`, [`scanner`] is `go/scanner`, and
//! [`literal`] is the quoting half of `strconv`.

pub mod literal;
pub mod scanner;
pub mod token;
mod unicode;
