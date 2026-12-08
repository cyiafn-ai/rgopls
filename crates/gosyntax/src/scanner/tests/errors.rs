//! `TestScanErrors`, `TestUTF16`, `TestIssue10213` and `TestIssue28112`, and
//! the order of the errors.

use super::super::{Mode, Scanner};
use super::{scan_all, show};
use crate::token::Token;

/// A source, its first token, and the one error scanning that token reports.
#[derive(Clone, Copy)]
struct Case {
    src: &'static [u8],
    token: Token,
    /// The offset of the error, or 0 without one.
    pos: u32,
    /// The text of the token. Upstream does not check it for illegal tokens.
    text: &'static [u8],
    /// The message, or nothing when the token is valid.
    error: &'static str,
}

const fn case(src: &'static [u8], token: Token, pos: u32, error: &'static str) -> Case {
    let text = src;
    Case {
        src,
        token,
        pos,
        text,
        error,
    }
}

/// A case whose token ends before the source does.
const fn prefix(case: Case, text: &'static [u8]) -> Case {
    Case { text, ..case }
}

const IN_ESCAPE: &str = "illegal character U+0027 ''' in escape sequence";
const OPEN_ESCAPE: &str = "escape sequence not terminated";
const OPEN_RUNE: &str = "rune literal not terminated";
const OPEN_STRING: &str = "string literal not terminated";
const BYTE_ORDER_MARK: &str = "illegal byte order mark";

const CASES: &[Case] = &[
    case(b"\x07", Token::Illegal, 0, "illegal character U+0007"),
    case(b"#", Token::Illegal, 0, "illegal character U+0023 '#'"),
    case(
        "…".as_bytes(),
        Token::Illegal,
        0,
        "illegal character U+2026 '…'",
    ),
    // Two periods are two tokens and no error.
    prefix(case(b"..", Token::Period, 0, ""), b"."),
    case(b"' '", Token::Char, 0, ""),
    case(b"''", Token::Char, 0, "illegal rune literal"),
    case(b"'12'", Token::Char, 0, "illegal rune literal"),
    case(b"'123'", Token::Char, 0, "illegal rune literal"),
    case(b"'\\0'", Token::Char, 3, IN_ESCAPE),
    case(b"'\\07'", Token::Char, 4, IN_ESCAPE),
    case(b"'\\8'", Token::Char, 2, "unknown escape sequence"),
    case(
        b"'\\08'",
        Token::Char,
        3,
        "illegal character U+0038 '8' in escape sequence",
    ),
    case(b"'\\x'", Token::Char, 3, IN_ESCAPE),
    case(b"'\\x0'", Token::Char, 4, IN_ESCAPE),
    case(
        b"'\\x0g'",
        Token::Char,
        4,
        "illegal character U+0067 'g' in escape sequence",
    ),
    case(b"'\\u'", Token::Char, 3, IN_ESCAPE),
    case(b"'\\u0'", Token::Char, 4, IN_ESCAPE),
    case(b"'\\u00'", Token::Char, 5, IN_ESCAPE),
    case(b"'\\u000'", Token::Char, 6, IN_ESCAPE),
    case(b"'\\u000", Token::Char, 6, OPEN_ESCAPE),
    case(b"'\\u0000'", Token::Char, 0, ""),
    case(b"'\\U'", Token::Char, 3, IN_ESCAPE),
    case(b"'\\U0'", Token::Char, 4, IN_ESCAPE),
    case(b"'\\U00'", Token::Char, 5, IN_ESCAPE),
    case(b"'\\U000'", Token::Char, 6, IN_ESCAPE),
    case(b"'\\U0000'", Token::Char, 7, IN_ESCAPE),
    case(b"'\\U00000'", Token::Char, 8, IN_ESCAPE),
    case(b"'\\U000000'", Token::Char, 9, IN_ESCAPE),
    case(b"'\\U0000000'", Token::Char, 10, IN_ESCAPE),
    case(b"'\\U0000000", Token::Char, 10, OPEN_ESCAPE),
    case(b"'\\U00000000'", Token::Char, 0, ""),
    case(
        b"'\\Uffffffff'",
        Token::Char,
        2,
        "escape sequence is invalid Unicode code point",
    ),
    case(b"'", Token::Char, 0, OPEN_RUNE),
    case(b"'\\", Token::Char, 2, OPEN_ESCAPE),
    prefix(case(b"'\n", Token::Char, 0, OPEN_RUNE), b"'"),
    prefix(case(b"'\n   ", Token::Char, 0, OPEN_RUNE), b"'"),
    case(b"\"\"", Token::String, 0, ""),
    case(b"\"abc", Token::String, 0, OPEN_STRING),
    prefix(case(b"\"abc\n", Token::String, 0, OPEN_STRING), b"\"abc"),
    prefix(case(b"\"abc\n   ", Token::String, 0, OPEN_STRING), b"\"abc"),
    case(b"``", Token::String, 0, ""),
    case(b"`", Token::String, 0, "raw string literal not terminated"),
    case(b"/**/", Token::Comment, 0, ""),
    case(b"/*", Token::Comment, 0, "comment not terminated"),
    case(b"077", Token::Int, 0, ""),
    case(b"078.", Token::Float, 0, ""),
    case(b"07801234567.", Token::Float, 0, ""),
    case(b"078e0", Token::Float, 0, ""),
    case(b"0E", Token::Float, 2, "exponent has no digits"),
    case(b"078", Token::Int, 2, "invalid digit '8' in octal literal"),
    case(
        b"07090000008",
        Token::Int,
        3,
        "invalid digit '9' in octal literal",
    ),
    case(b"0x", Token::Int, 2, "hexadecimal literal has no digits"),
    case(b"\"abc\x00def\"", Token::String, 4, "illegal character NUL"),
    case(
        b"\"abc\x80def\"",
        Token::String,
        4,
        "illegal UTF-8 encoding",
    ),
    // Only a byte order mark at the very start is ignored.
    case(
        "\u{feff}\u{feff}".as_bytes(),
        Token::Illegal,
        3,
        BYTE_ORDER_MARK,
    ),
    case("//\u{feff}".as_bytes(), Token::Comment, 2, BYTE_ORDER_MARK),
    case("'\u{feff}'".as_bytes(), Token::Char, 1, BYTE_ORDER_MARK),
    case(
        "\"abc\u{feff}def\"".as_bytes(),
        Token::String,
        4,
        BYTE_ORDER_MARK,
    ),
    prefix(
        case(b"abc\x00def", Token::Ident, 3, "illegal character NUL"),
        b"abc",
    ),
    prefix(
        case(b"abc\x00", Token::Ident, 3, "illegal character NUL"),
        b"abc",
    ),
    case(
        "“abc”".as_bytes(),
        Token::Illegal,
        0,
        "curly quotation mark '“' (use neutral '\"')",
    ),
];

/// Every error of `scanner` so far, as `#offset: message`.
fn errors_of(scanner: &Scanner<'_>) -> Vec<String> {
    let errors = scanner.errors().iter();
    errors
        .map(|error| format!("#{}: {}", error.pos, error.message))
        .collect()
}

#[test]
fn the_first_token_of_malformed_source_carries_upstream_s_error() {
    for case in CASES {
        let name = show(case.src);
        let mut scanner = Scanner::new(case.src, Mode::ScanComments);
        let lexeme = scanner.scan();
        assert_eq!(lexeme.token, case.token, "token of {name}");
        if lexeme.token != Token::Illegal {
            assert_eq!(
                show(scanner.text(lexeme)),
                show(case.text),
                "text of {name}"
            );
        }
        let want: Vec<String> = (!case.error.is_empty())
            .then(|| format!("#{}: {}", case.pos, case.error))
            .into_iter()
            .collect();
        assert_eq!(errors_of(&scanner), want, "errors of {name}");
    }
}

#[test]
fn utf16_source_is_two_errors_and_one_token() {
    // A byte order mark and "package p", big-endian and then little-endian.
    let sources: [&[u8]; 2] = [
        b"\xfe\xff\x00p\x00a\x00c\x00k\x00a\x00g\x00e\x00 \x00p",
        b"\xff\xfep\x00a\x00c\x00k\x00a\x00g\x00e\x00 \x00p\x00",
    ];
    for src in sources {
        let mut scanner = Scanner::new(src, Mode::SkipComments);
        let first = scanner.scan();
        let want = [
            "#0: illegal UTF-8 encoding (got UTF-16)",
            "#0: illegal character U+FFFD '\u{fffd}'",
        ];
        assert_eq!(errors_of(&scanner), want, "errors of {}", show(src));
        assert_eq!(
            scanner.text(first).len(),
            src.len(),
            "the token takes it all"
        );
        assert_eq!(scanner.scan().token, Token::Eof, "nothing follows");
        assert_eq!(errors_of(&scanner), want, "errors at the end");
    }
}

/// `TestIssue10213`: no comment comes back when comments are skipped.
#[test]
fn skipped_comments_never_come_back_as_tokens() {
    let src = "
		var (
			A = 1 // foo
		)

		var (
			B = 2
			// foo
		)

		var C = 3 // foo

		var D = 4
		// foo

		func anycode() {
		// foo
		}
	";
    let (lexemes, parts) = scan_all(src.as_bytes(), Mode::SkipComments);
    let names: Vec<&str> = lexemes.iter().map(|lexeme| lexeme.token.as_str()).collect();
    let want = "var ( IDENT = INT ; ) ; var ( IDENT = INT ; ) ; var IDENT = INT ; \
                var IDENT = INT ; func IDENT ( ) { } ; EOF";
    assert_eq!(names.join(" "), want, "tokens");
    assert_eq!(parts.errors, [], "errors");
}

/// `TestIssue28112`: two periods are never one token, also at the end.
#[test]
fn two_periods_are_two_tokens() {
    let src = b"... .. 0.. ..";
    let (lexemes, _) = scan_all(src, Mode::SkipComments);
    let names: Vec<&str> = lexemes.iter().map(|lexeme| lexeme.token.as_str()).collect();
    assert_eq!(names.join(" "), "... . . FLOAT . . . EOF", "tokens");
    let float = lexemes.iter().find(|lexeme| lexeme.token == Token::Float);
    assert_eq!(
        float.map(|lexeme| (lexeme.pos, lexeme.end)),
        Some((7, 9)),
        "0."
    );
}

/// Sources that report a later error before an earlier one, and the
/// offsets of their errors in the order `go/scanner` reports them.
const REPORTED_BACKWARDS: [&[u8]; 3] = [b"\"\\q", b"/* \x00", b"`\x00"];
const REPORT_ORDER: [[u32; 2]; 3] = [[2, 0], [3, 0], [1, 0]];

/// Not an upstream test: errors stay in the order they are reported, which
/// is not the order of their positions. The parser drops an error on the
/// line of the one reported before it, so the order shows in its answer.
#[test]
fn errors_are_in_the_order_of_their_report() {
    for (src, want) in REPORTED_BACKWARDS.into_iter().zip(REPORT_ORDER) {
        let (_, parts) = scan_all(src, Mode::ScanComments);
        let got: Vec<u32> = parts.errors.iter().map(|error| error.pos).collect();
        assert_eq!(got, want, "{}", show(src));
    }
}
