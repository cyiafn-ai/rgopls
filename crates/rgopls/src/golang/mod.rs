//! What gopls answers about the text of one Go file: its package
//! `internal/golang`, a question at a time.

pub mod assign;
pub mod codeaction;
pub mod completion;
pub mod definition;
pub mod enclosing;
mod file;
pub mod find;
pub mod fmtstr;
pub mod folding;
pub mod goimports;
pub mod header;
pub mod highlight;
pub mod hover;
pub mod implementation;
pub mod implementers;
pub mod inlay;
pub mod mend;
pub mod objectpath;
pub mod objects;
pub mod references;
pub mod rename;
pub mod selection;
pub mod semtok;
pub mod stdlib;
pub mod symbols;
pub mod typedef;
pub mod wsymbol;

pub use file::File;

#[cfg(test)]
mod tests;
