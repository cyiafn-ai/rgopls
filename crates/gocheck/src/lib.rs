//! The type checker of Go packages: a port of the checker of Go's
//! `go/types`, on the types of the crate `gotypes`.
//!
//! [`check`] takes the parsed files of one package and answers what
//! Go's `Config.Check` answers: the package with its objects, the
//! errors, and for every expression and identifier what it is. The
//! checker is built in slices, and [`check`] declines a package that
//! needs more than is built.

mod appends;
mod arguments;
mod ask;
mod assert;
mod assign;
mod assignments;
mod binary;
mod built;
mod builtins;
mod call;
mod checker;
mod cleanup;
mod code;
mod comparison;
mod constant;
mod conversion;
mod cycles;
mod decl;
mod declinfo;
mod deep;
mod delayed;
mod expr;
mod flow;
mod funcargs;
mod funcinst;
mod funcs;
mod ident;
mod imports;
mod index;
mod indexset;
mod info;
mod initorder;
mod instances;
mod interfaces;
mod labels;
mod literals;
mod local;
mod makes;
mod maplit;
mod mono;
mod numbers;
mod operand;
mod range;
mod recv;
mod report;
mod resolve;
mod scope;
mod selector;
mod shift;
mod signature;
mod source;
mod stmt;
mod structlit;
mod structs;
mod terminating;
#[cfg(test)]
mod tests;
mod tparams;
mod typesets;
mod typeswitch;
mod typexpr;
mod unary;
mod union;
mod unsafes;
mod untyped;
mod validtype;
mod version;

pub use built::Unchecked;
pub use checker::{Checked, Config, check};
pub use code::Code;
pub use conversion::converts;
pub use imports::Importer;
pub use info::{Declared, FileInfo, Instantiation, TypeAndValue};
pub use initorder::{InitOrder, Initializer};
pub use operand::Mode;
pub use report::Error;
pub use source::Source;
