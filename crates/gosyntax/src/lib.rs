//! The Go front end of the language server: tokens, the scanner, the
//! decoding and quoting of literals, the syntax tree and the parser.
//!
//! Each module follows its Go counterpart token for token and message for
//! message: [`token`] is `go/token`, [`scanner`] is `go/scanner`,
//! [`literal`] is the quoting half of `strconv`, [`ast`] is `go/ast` and
//! [`parser`] is `go/parser`.

pub mod ast;
pub mod literal;
pub mod parser;
pub mod scanner;
pub mod token;
