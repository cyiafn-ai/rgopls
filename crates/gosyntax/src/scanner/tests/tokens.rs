//! `TestScan`, `TestStripCR`, `TestScannerEnd` and the tests of scanner
//! reuse.

use super::super::{LineColumn, Mode, Scanner, line_column, strip_carriage_returns};
use super::{scan_all, show};
use crate::token::Token;

/// What separates the tokens of the source built from the tables.
const WHITESPACE: &str = "  \t  \n\n\n";
/// The index of the first newline of [`WHITESPACE`].
const FIRST_NEWLINE: usize = 5;

/// Comments.
const SPECIAL: &[(Token, &str)] = &[
    (Token::Comment, "/* a comment */"),
    (Token::Comment, "// a comment \n"),
    (Token::Comment, "/*\r*/"),
    (Token::Comment, "/**\r/*/"),
    (Token::Comment, "/**\r\r/*/"),
    (Token::Comment, "//\r\n"),
];

/// Identifiers and basic type literals.
const LITERALS: &[(Token, &str)] = &[
    (Token::Ident, "foobar"),
    (Token::Ident, "a۰۱۸"),
    (Token::Ident, "foo६४"),
    (Token::Ident, "bar９８７６"),
    (Token::Ident, "ŝ"),
    (Token::Ident, "ŝfoo"),
    (Token::Int, "0"),
    (Token::Int, "1"),
    (Token::Int, "123456789012345678890"),
    (Token::Int, "01234567"),
    (Token::Int, "0xcafebabe"),
    (Token::Float, "0."),
    (Token::Float, ".0"),
    (Token::Float, "3.14159265"),
    (Token::Float, "1e0"),
    (Token::Float, "1e+100"),
    (Token::Float, "1e-100"),
    (Token::Float, "2.71828e-1000"),
    (Token::Imag, "0i"),
    (Token::Imag, "1i"),
    (Token::Imag, "012345678901234567889i"),
    (Token::Imag, "123456789012345678890i"),
    (Token::Imag, "0.i"),
    (Token::Imag, ".0i"),
    (Token::Imag, "3.14159265i"),
    (Token::Imag, "1e0i"),
    (Token::Imag, "1e+100i"),
    (Token::Imag, "1e-100i"),
    (Token::Imag, "2.71828e-1000i"),
    (Token::Char, "'a'"),
    (Token::Char, "'\\000'"),
    (Token::Char, "'\\xFF'"),
    (Token::Char, "'\\uff16'"),
    (Token::Char, "'\\U0000ff16'"),
    (Token::String, "`foobar`"),
    (Token::String, "`foo\n\t                        bar`"),
    (Token::String, "`\r`"),
    (Token::String, "`foo\r\nbar`"),
];

/// Operators and delimiters.
const OPERATORS: &[(Token, &str)] = &[
    (Token::Add, "+"),
    (Token::Sub, "-"),
    (Token::Mul, "*"),
    (Token::Quo, "/"),
    (Token::Rem, "%"),
    (Token::And, "&"),
    (Token::Or, "|"),
    (Token::Xor, "^"),
    (Token::Shl, "<<"),
    (Token::Shr, ">>"),
    (Token::AndNot, "&^"),
    (Token::AddAssign, "+="),
    (Token::SubAssign, "-="),
    (Token::MulAssign, "*="),
    (Token::QuoAssign, "/="),
    (Token::RemAssign, "%="),
    (Token::AndAssign, "&="),
    (Token::OrAssign, "|="),
    (Token::XorAssign, "^="),
    (Token::ShlAssign, "<<="),
    (Token::ShrAssign, ">>="),
    (Token::AndNotAssign, "&^="),
    (Token::Land, "&&"),
    (Token::Lor, "||"),
    (Token::Arrow, "<-"),
    (Token::Inc, "++"),
    (Token::Dec, "--"),
    (Token::Eql, "=="),
    (Token::Lss, "<"),
    (Token::Gtr, ">"),
    (Token::Assign, "="),
    (Token::Not, "!"),
    (Token::Neq, "!="),
    (Token::Leq, "<="),
    (Token::Geq, ">="),
    (Token::Define, ":="),
    (Token::Ellipsis, "..."),
    (Token::Lparen, "("),
    (Token::Lbrack, "["),
    (Token::Lbrace, "{"),
    (Token::Comma, ","),
    (Token::Period, "."),
    (Token::Rparen, ")"),
    (Token::Rbrack, "]"),
    (Token::Rbrace, "}"),
    (Token::Semicolon, ";"),
    (Token::Colon, ":"),
    (Token::Tilde, "~"),
];

/// Keywords.
const KEYWORDS: &[(Token, &str)] = &[
    (Token::Break, "break"),
    (Token::Case, "case"),
    (Token::Chan, "chan"),
    (Token::Const, "const"),
    (Token::Continue, "continue"),
    (Token::Default, "default"),
    (Token::Defer, "defer"),
    (Token::Else, "else"),
    (Token::Fallthrough, "fallthrough"),
    (Token::For, "for"),
    (Token::Func, "func"),
    (Token::Go, "go"),
    (Token::Goto, "goto"),
    (Token::If, "if"),
    (Token::Import, "import"),
    (Token::Interface, "interface"),
    (Token::Map, "map"),
    (Token::Package, "package"),
    (Token::Range, "range"),
    (Token::Return, "return"),
    (Token::Select, "select"),
    (Token::Struct, "struct"),
    (Token::Switch, "switch"),
    (Token::Type, "type"),
    (Token::Var, "var"),
];

/// The class of a token, as upstream's `tokenclass` computes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Special,
    Literal,
    Operator,
    Keyword,
}

fn class_of(token: Token) -> Class {
    if token.is_literal() {
        Class::Literal
    } else if token.is_operator() {
        Class::Operator
    } else if token.is_keyword() {
        Class::Keyword
    } else {
        Class::Special
    }
}

/// The tokens after which the Go specification ends a statement at a
/// newline.
fn ends_statement(token: Token) -> bool {
    let closers = [
        Token::Break,
        Token::Continue,
        Token::Fallthrough,
        Token::Return,
        Token::Inc,
        Token::Dec,
        Token::Rparen,
        Token::Rbrack,
        Token::Rbrace,
    ];
    token.is_literal() || closers.contains(&token)
}

fn newlines(text: &str) -> u32 {
    u32::try_from(text.matches('\n').count()).unwrap()
}

fn offset(index: usize) -> u32 {
    u32::try_from(index).unwrap()
}

/// The text upstream's scanner returns for the comment or raw string `text`
/// of the table: without carriage returns, and without the newline that ends
/// a `//` comment.
fn upstream_literal(text: &str) -> Vec<u8> {
    let text = match text.strip_suffix('\n') {
        Some(comment) if text.starts_with("//") => comment,
        Some(_) | None => text,
    };
    strip_carriage_returns(text.as_bytes()).into_owned()
}

#[test]
fn every_token_scans_with_its_position_class_and_text() {
    let tables = [
        (Class::Special, SPECIAL),
        (Class::Literal, LITERALS),
        (Class::Operator, OPERATORS),
        (Class::Keyword, KEYWORDS),
    ];
    let rows = || {
        tables
            .iter()
            .flat_map(|&(class, table)| table.iter().map(move |row| (class, row)))
    };
    let source: String = rows()
        .flat_map(|(_, &(_, text))| [text, WHITESPACE])
        .collect();
    let mut scanner = Scanner::new(source.as_bytes(), Mode::ScanComments);
    let (mut start, mut line) = (0, 0);
    for (class, &(token, text)) in rows() {
        let lexeme = scanner.scan();
        assert_eq!(lexeme.pos, offset(start), "position of {text}");
        let at = line_column(scanner.lines(), lexeme.pos);
        assert_eq!(at, LineColumn { line, column: 0 }, "line of {text}");
        assert_eq!(lexeme.token, token, "token of {text}");
        assert_eq!(class_of(lexeme.token), class, "class of {text}");
        let got = strip_carriage_returns(scanner.text(lexeme));
        assert_eq!(
            show(&got),
            show(&upstream_literal(text)),
            "literal of {text}"
        );
        if ends_statement(token) {
            let newline = offset(start + text.len() + FIRST_NEWLINE);
            let semicolon = scanner.scan();
            let got = (semicolon.token, semicolon.pos, semicolon.end);
            assert_eq!(got, (Token::Semicolon, newline, newline), "after {text}");
        }
        start += text.len() + WHITESPACE.len();
        line += newlines(text) + newlines(WHITESPACE);
    }
    let end = scanner.scan();
    let got = (end.token, end.pos, end.end);
    let length = offset(source.len());
    assert_eq!(got, (Token::Eof, length, length), "end of the source");
    // The last newline of the source starts no line, as in go/token.
    let last = LineColumn {
        line: newlines(&source) - 1,
        column: 1,
    };
    assert_eq!(
        line_column(scanner.lines(), end.pos),
        last,
        "line of the end"
    );
    assert_eq!(scanner.errors(), [], "errors");
}

#[test]
fn carriage_returns_are_stripped_as_upstream_strips_them() {
    let cases = [
        ("//\n", "//\n"),
        ("//\r\n", "//\n"),
        ("//\r\r\r\n", "//\n"),
        ("//\r*\r/\r\n", "//*/\n"),
        ("/**/", "/**/"),
        ("/*\r/*/", "/*/*/"),
        ("/*\r*/", "/**/"),
        ("/**\r/*/", "/**\r/*/"),
        ("/*\r/\r*\r/*/", "/*/*\r/*/"),
        ("/*\r\r\r\r*/", "/**/"),
        ("`\r`", "``"),
        ("`*\r/`", "`*/`"),
    ];
    for (have, want) in cases {
        let got = strip_carriage_returns(have.as_bytes());
        assert_eq!(
            show(&got),
            show(want.as_bytes()),
            "{}",
            show(have.as_bytes())
        );
    }
}

/// A token, its start and its end.
type Extent = (Token, u32, u32);

/// Checks the token, start and end of every lexeme of `src`.
fn assert_spans(src: &str, want: &[Extent]) {
    let (lexemes, parts) = scan_all(src.as_bytes(), Mode::ScanComments);
    let got: Vec<_> = lexemes
        .iter()
        .map(|lexeme| (lexeme.token, lexeme.pos, lexeme.end))
        .collect();
    assert_eq!(got, want, "{src}");
    assert_eq!(parts.errors, [], "{src}");
}

/// `TestScannerEnd`, with offsets in place of positions. A semicolon
/// inserted at a newline is empty here, where upstream's ends after the
/// newline.
#[test]
fn every_lexeme_ends_where_its_text_ends() {
    use Token as T;
    assert_spans(
        "+ - / >> == =",
        &[
            (T::Add, 0, 1),
            (T::Sub, 2, 3),
            (T::Quo, 4, 5),
            (T::Shr, 6, 8),
            (T::Eql, 9, 11),
            (T::Assign, 12, 13),
            (T::Eof, 13, 13),
        ],
    );
    assert_spans(
        "{([])}",
        &[
            (T::Lbrace, 0, 1),
            (T::Lparen, 1, 2),
            (T::Lbrack, 2, 3),
            (T::Rbrack, 3, 4),
            (T::Rparen, 4, 5),
            (T::Rbrace, 5, 6),
            (T::Semicolon, 6, 6),
            (T::Eof, 6, 6),
        ],
    );
    assert_spans(
        "\"foo\" 123 1.23 0b11",
        &[
            (T::String, 0, 5),
            (T::Int, 6, 9),
            (T::Float, 10, 14),
            (T::Int, 15, 19),
            (T::Semicolon, 19, 19),
            (T::Eof, 19, 19),
        ],
    );
    let foo = (T::Ident, 0, 3);
    assert_spans("foo", &[foo, (T::Semicolon, 3, 3), (T::Eof, 3, 3)]);
    assert_spans("foo\n", &[foo, (T::Semicolon, 3, 3), (T::Eof, 4, 4)]);
    assert_spans("foo;", &[foo, (T::Semicolon, 3, 4), (T::Eof, 4, 4)]);
    assert_spans("foo;\n", &[foo, (T::Semicolon, 3, 4), (T::Eof, 5, 5)]);
    assert_spans(
        "foo /*\n*/ bar",
        &[
            foo,
            (T::Comment, 4, 9),
            (T::Semicolon, 6, 6),
            (T::Ident, 10, 13),
            (T::Semicolon, 13, 13),
            (T::Eof, 13, 13),
        ],
    );
    assert_spans(
        "\u{feff}foo",
        &[(T::Ident, 3, 6), (T::Semicolon, 6, 6), (T::Eof, 6, 6)],
    );
}

/// `TestInit`, `TestScanReuseSemiInNewlineComment` and `TestScannerEndReuse`:
/// upstream reuses one scanner, and here a second one starts from nothing.
#[test]
fn a_new_scanner_knows_nothing_of_an_earlier_one() {
    let mut first = Scanner::new(b"if true { }", Mode::SkipComments);
    let tokens = [first.scan(), first.scan(), first.scan()].map(|lexeme| lexeme.token);
    assert_eq!(
        tokens,
        [Token::If, Token::Ident, Token::Lbrace],
        "first scan"
    );
    let mut second = Scanner::new(b"go true { ]", Mode::SkipComments);
    assert_eq!(second.scan().token, Token::Go, "second scan");
    assert_eq!(
        (first.errors(), second.errors()),
        ([].as_slice(), [].as_slice()),
        "errors"
    );

    // The first scanner stops with a semicolon pending inside the comment.
    let src = b"identifier /*a\nb*/ + other";
    let mut pending = Scanner::new(src, Mode::ScanComments);
    let tokens = [pending.scan(), pending.scan()].map(|lexeme| lexeme.token);
    assert_eq!(
        tokens,
        [Token::Ident, Token::Comment],
        "before the semicolon"
    );
    let mut fresh = Scanner::new(src, Mode::ScanComments);
    assert_eq!(fresh.scan().token, Token::Ident, "a fresh scanner");
    assert_eq!(
        pending.scan().token,
        Token::Semicolon,
        "the pending semicolon"
    );
}
