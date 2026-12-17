//! The text of Go string and rune literals: [`unquote`] reads a literal as
//! `strconv.Unquote` does, and [`quote`] writes one as `strconv.Quote` does.
//!
//! A Go string is a sequence of bytes and need not be UTF-8: `"\xff"` is a
//! string of one byte. The `_bytes` functions work on such strings exactly;
//! [`unquote`] and [`quote`] are the same functions for text that is UTF-8.

mod decode;
mod encode;
mod float;
#[cfg(test)]
mod tests;

pub use decode::{
    Prefix, UnquoteError, parse_bool, unquote, unquote_bytes, unquote_char, unquote_first,
    unquote_prefix,
};
pub use encode::{can_backquote, is_print, quote, quote_bytes, quote_rune};
pub use float::format_float;
