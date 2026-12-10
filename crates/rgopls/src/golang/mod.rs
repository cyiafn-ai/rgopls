//! What gopls answers about the text of one Go file: its package
//! `internal/golang`, a question at a time.

pub mod enclosing;
mod file;
pub mod folding;
pub mod mend;
pub mod selection;

pub use file::File;

#[cfg(test)]
mod tests;
