//! gopls's fuzzy matchers, from its `internal/fuzzy` package: how well
//! a name matches what the user typed.
//!
//! [`Matcher`] scores completion candidates and workspace symbols with a
//! table over the bytes of pattern and candidate. [`SymbolMatcher`] is the
//! faster, linear matcher of workspace symbols, which favours matches near
//! the right end of a qualified name. Both give the scores Go gives, bit
//! for bit, because editors sort by them.

mod matcher;
mod roles;
mod symbol;

pub use matcher::{MAX_INPUT_SIZE, MAX_PATTERN_SIZE, Matcher, best_match};
pub use symbol::SymbolMatcher;

#[cfg(test)]
mod tests;
