//! JSON as gopls reads and writes it: the same values, the same error
//! messages and the same output bytes as Go's `encoding/json`.
//!
//! [`parse()`] borrows strings from its input, and [`write()`] produces what
//! `json.Marshal` would.

mod cursor;
mod fault;
mod parse;
mod scan;
mod string;
#[cfg(test)]
mod tests;
mod value;
mod write;

pub use cursor::Cursor;
pub use fault::{Context, Escape, Kind, Rune, SyntaxError};
pub use parse::{MAX_DEPTH, parse};
pub use scan::{Shape, depth, is_field, members, raw};
pub use value::{Number, Object, Value};
pub use write::{
    to_string, to_string_pretty, write, write_compact, write_int, write_pretty, write_str,
};
