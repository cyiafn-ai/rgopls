//! The tests of `go/scanner`'s `scanner_test.go`, table for table, and a scan
//! of every Go file in the vendored gopls marker tests.
//!
//! Upstream scans most tables with semicolon insertion switched off, a mode
//! it keeps for its own tests. That mode does not exist here, so these tests
//! expect the inserted semicolons instead.

mod corpus;
mod directives;
mod errors;
mod numbers;
mod semicolons;
mod tokens;

use super::{Lexeme, Mode, Parts, Scanner};
use crate::token::Token;

/// Every lexeme of `src`, the end of the source included, and the tables the
/// scanner built.
fn scan_all(src: &[u8], mode: Mode) -> (Vec<Lexeme>, Parts) {
    let mut scanner = Scanner::new(src, mode);
    let mut lexemes = Vec::new();
    // No scan returns nothing, and a byte yields at most a token and a
    // semicolon, so a correct scanner ends well within this bound.
    for _ in 0..=2 * src.len() + 2 {
        let lexeme = scanner.scan();
        lexemes.push(lexeme);
        if lexeme.token == Token::Eof {
            return (lexemes, scanner.into_parts());
        }
    }
    panic!("the scanner does not reach the end of {}", show(src));
}

/// The next lexeme that is not a semicolon.
fn scan_past_semicolons(scanner: &mut Scanner<'_>) -> Lexeme {
    loop {
        let lexeme = scanner.scan();
        if lexeme.token != Token::Semicolon {
            return lexeme;
        }
    }
}

/// `bytes` as printable text, for failure messages.
fn show(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}
