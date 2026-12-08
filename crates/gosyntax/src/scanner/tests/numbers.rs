//! `TestNumbers`: every form of number literal, valid and malformed.

use super::super::{Mode, Scanner};
use crate::token::Token;

/// A source, its first token, the texts of all its tokens, and the first
/// error of the first token.
type Case = (Token, &'static str, &'static str, &'static str);

const NO_DIGITS: &str = "exponent has no digits";
const NEEDS_P: &str = "hexadecimal mantissa requires a 'p' exponent";
const SEPARATOR: &str = "'_' must separate successive digits";
const BINARY_POINT: &str = "invalid radix point in binary literal";
const OCTAL_POINT: &str = "invalid radix point in octal literal";

const BINARY: &[Case] = &[
    (Token::Int, "0b0", "0b0", ""),
    (Token::Int, "0b1010", "0b1010", ""),
    (Token::Int, "0B1110", "0B1110", ""),
    (Token::Int, "0b", "0b", "binary literal has no digits"),
    (
        Token::Int,
        "0b0190",
        "0b0190",
        "invalid digit '9' in binary literal",
    ),
    // Only decimal digits belong to a binary literal.
    (Token::Int, "0b01a0", "0b01 a0", ""),
    (Token::Float, "0b.", "0b.", BINARY_POINT),
    (Token::Float, "0b.1", "0b.1", BINARY_POINT),
    (Token::Float, "0b1.0", "0b1.0", BINARY_POINT),
    (
        Token::Float,
        "0b1e10",
        "0b1e10",
        "'e' exponent requires decimal mantissa",
    ),
    (
        Token::Float,
        "0b1P-1",
        "0b1P-1",
        "'P' exponent requires hexadecimal mantissa",
    ),
    (Token::Imag, "0b10i", "0b10i", ""),
    (Token::Imag, "0b10.0i", "0b10.0i", BINARY_POINT),
];

const OCTAL: &[Case] = &[
    (Token::Int, "0o0", "0o0", ""),
    (Token::Int, "0o1234", "0o1234", ""),
    (Token::Int, "0O1234", "0O1234", ""),
    (Token::Int, "0o", "0o", "octal literal has no digits"),
    (
        Token::Int,
        "0o8123",
        "0o8123",
        "invalid digit '8' in octal literal",
    ),
    (
        Token::Int,
        "0o1293",
        "0o1293",
        "invalid digit '9' in octal literal",
    ),
    (Token::Int, "0o12a3", "0o12 a3", ""),
    (Token::Float, "0o.", "0o.", OCTAL_POINT),
    (Token::Float, "0o.2", "0o.2", OCTAL_POINT),
    (Token::Float, "0o1.2", "0o1.2", OCTAL_POINT),
    (
        Token::Float,
        "0o1E+2",
        "0o1E+2",
        "'E' exponent requires decimal mantissa",
    ),
    (
        Token::Float,
        "0o1p10",
        "0o1p10",
        "'p' exponent requires hexadecimal mantissa",
    ),
    (Token::Imag, "0o10i", "0o10i", ""),
    (
        Token::Imag,
        "0o10e0i",
        "0o10e0i",
        "'e' exponent requires decimal mantissa",
    ),
    // Octal literals with a bare leading zero.
    (Token::Int, "0", "0", ""),
    (Token::Int, "0123", "0123", ""),
    (
        Token::Int,
        "08123",
        "08123",
        "invalid digit '8' in octal literal",
    ),
    (
        Token::Int,
        "01293",
        "01293",
        "invalid digit '9' in octal literal",
    ),
    (Token::Int, "0F.", "0 F .", ""),
    (Token::Int, "0123F.", "0123 F .", ""),
    (Token::Int, "0123456x", "0123456 x", ""),
];

const DECIMAL: &[Case] = &[
    (Token::Int, "1", "1", ""),
    (Token::Int, "1234", "1234", ""),
    (Token::Int, "1f", "1 f", ""),
    (Token::Imag, "0i", "0i", ""),
    (Token::Imag, "0678i", "0678i", ""),
    (Token::Float, "0.", "0.", ""),
    (Token::Float, "123.", "123.", ""),
    (Token::Float, "0123.", "0123.", ""),
    (Token::Float, ".0", ".0", ""),
    (Token::Float, ".123", ".123", ""),
    (Token::Float, ".0123", ".0123", ""),
    (Token::Float, "0.0", "0.0", ""),
    (Token::Float, "123.123", "123.123", ""),
    (Token::Float, "0123.0123", "0123.0123", ""),
    (Token::Float, "0e0", "0e0", ""),
    (Token::Float, "123e+0", "123e+0", ""),
    (Token::Float, "0123E-1", "0123E-1", ""),
    (Token::Float, "0.e+1", "0.e+1", ""),
    (Token::Float, "123.E-10", "123.E-10", ""),
    (Token::Float, "0123.e123", "0123.e123", ""),
    (Token::Float, ".0e-1", ".0e-1", ""),
    (Token::Float, ".123E+10", ".123E+10", ""),
    (Token::Float, ".0123E123", ".0123E123", ""),
    (Token::Float, "0.0e1", "0.0e1", ""),
    (Token::Float, "123.123E-10", "123.123E-10", ""),
    (Token::Float, "0123.0123e+456", "0123.0123e+456", ""),
    (Token::Float, "0e", "0e", NO_DIGITS),
    (Token::Float, "0E+", "0E+", NO_DIGITS),
    (Token::Float, "1e+f", "1e+ f", NO_DIGITS),
    (
        Token::Float,
        "0p0",
        "0p0",
        "'p' exponent requires hexadecimal mantissa",
    ),
    (
        Token::Float,
        "1.0P-1",
        "1.0P-1",
        "'P' exponent requires hexadecimal mantissa",
    ),
    (Token::Imag, "0.i", "0.i", ""),
    (Token::Imag, ".123i", ".123i", ""),
    (Token::Imag, "123.123i", "123.123i", ""),
    (Token::Imag, "123e+0i", "123e+0i", ""),
    (Token::Imag, "123.E-10i", "123.E-10i", ""),
    (Token::Imag, ".123E+10i", ".123E+10i", ""),
];

const HEXADECIMAL: &[Case] = &[
    (Token::Int, "0x0", "0x0", ""),
    (Token::Int, "0x1234", "0x1234", ""),
    (Token::Int, "0xcafef00d", "0xcafef00d", ""),
    (Token::Int, "0XCAFEF00D", "0XCAFEF00D", ""),
    (Token::Int, "0x", "0x", "hexadecimal literal has no digits"),
    (Token::Int, "0x1g", "0x1 g", ""),
    (Token::Imag, "0xf00i", "0xf00i", ""),
    (Token::Float, "0x0p0", "0x0p0", ""),
    (Token::Float, "0x12efp-123", "0x12efp-123", ""),
    (Token::Float, "0xABCD.p+0", "0xABCD.p+0", ""),
    (Token::Float, "0x.0189P-0", "0x.0189P-0", ""),
    (Token::Float, "0x1.ffffp+1023", "0x1.ffffp+1023", ""),
    (
        Token::Float,
        "0x.",
        "0x.",
        "hexadecimal literal has no digits",
    ),
    (Token::Float, "0x0.", "0x0.", NEEDS_P),
    (Token::Float, "0x.0", "0x.0", NEEDS_P),
    (Token::Float, "0x1.1", "0x1.1", NEEDS_P),
    (Token::Float, "0x1.1e0", "0x1.1e0", NEEDS_P),
    (Token::Float, "0x1.2gp1a", "0x1.2 gp1a", NEEDS_P),
    (Token::Float, "0x0p", "0x0p", NO_DIGITS),
    (Token::Float, "0xeP-", "0xeP-", NO_DIGITS),
    (Token::Float, "0x1234PAB", "0x1234P AB", NO_DIGITS),
    (Token::Float, "0x1.2p1a", "0x1.2p1 a", ""),
    (Token::Imag, "0xf00.bap+12i", "0xf00.bap+12i", ""),
];

const SEPARATORS: &[Case] = &[
    (Token::Int, "0b_1000_0001", "0b_1000_0001", ""),
    (Token::Int, "0o_600", "0o_600", ""),
    (Token::Int, "0_466", "0_466", ""),
    (Token::Int, "1_000", "1_000", ""),
    (Token::Float, "1_000.000_1", "1_000.000_1", ""),
    (Token::Imag, "10e+1_2_3i", "10e+1_2_3i", ""),
    (Token::Int, "0x_f00d", "0x_f00d", ""),
    (Token::Float, "0x_f00d.0p1_2", "0x_f00d.0p1_2", ""),
    (Token::Int, "0b__1000", "0b__1000", SEPARATOR),
    (Token::Int, "0o60___0", "0o60___0", SEPARATOR),
    (Token::Int, "0466_", "0466_", SEPARATOR),
    (Token::Float, "1_.", "1_.", SEPARATOR),
    (Token::Float, "0._1", "0._1", SEPARATOR),
    (Token::Float, "2.7_e0", "2.7_e0", SEPARATOR),
    (Token::Imag, "10e+12_i", "10e+12_i", SEPARATOR),
    (Token::Int, "0x___0", "0x___0", SEPARATOR),
    (Token::Float, "0x1.0_p0", "0x1.0_p0", SEPARATOR),
];

#[test]
fn number_literals_scan_as_upstream_scans_them() {
    let tables = [BINARY, OCTAL, DECIMAL, HEXADECIMAL, SEPARATORS];
    for &(token, src, texts, error) in tables.into_iter().flatten() {
        let mut scanner = Scanner::new(src.as_bytes(), Mode::SkipComments);
        for (index, want) in texts.split(' ').enumerate() {
            let lexeme = scanner.scan();
            if index == 0 {
                assert_eq!(lexeme.token, token, "token of {src}");
                let first = scanner.errors().first();
                let message = first.map_or("", |first| first.message.as_str());
                assert_eq!(message, error, "error of {src}");
            }
            assert_eq!(scanner.text(lexeme), want.as_bytes(), "text in {src}");
        }
        // Nothing is left, apart from the semicolon the end inserts.
        let rest = [scanner.scan(), scanner.scan()].map(|lexeme| lexeme.token);
        let all_read = rest == [Token::Semicolon, Token::Eof] || rest == [Token::Eof; 2];
        assert!(all_read, "{src} has more tokens");
    }
}
