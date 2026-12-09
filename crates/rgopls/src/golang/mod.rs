//! What gopls answers about the text of one Go file: its package
//! `internal/golang`, a question at a time.

mod file;
pub mod folding;

pub use file::File;

#[cfg(test)]
mod tests;
