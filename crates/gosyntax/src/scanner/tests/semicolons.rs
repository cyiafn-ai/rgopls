//! `TestSemicolons`: where the scanner inserts semicolons.

use super::super::Mode;
use super::{scan_all, show};
use crate::token::Token;

/// A source and its tokens, as `go/token` names them. A `;` is a semicolon
/// of either kind.
const CASES: &[(&str, &str)] = &[
    ("", ""),
    ("\u{feff};", ";"),
    (";", ";"),
    ("foo\n", "IDENT ;"),
    ("123\n", "INT ;"),
    ("1.2\n", "FLOAT ;"),
    ("'x'\n", "CHAR ;"),
    ("\"x\"\n", "STRING ;"),
    ("`x`\n", "STRING ;"),
    ("+\n", "+"),
    ("-\n", "-"),
    ("*\n", "*"),
    ("/\n", "/"),
    ("%\n", "%"),
    ("&\n", "&"),
    ("|\n", "|"),
    ("^\n", "^"),
    ("<<\n", "<<"),
    (">>\n", ">>"),
    ("&^\n", "&^"),
    ("+=\n", "+="),
    ("-=\n", "-="),
    ("*=\n", "*="),
    ("/=\n", "/="),
    ("%=\n", "%="),
    ("&=\n", "&="),
    ("|=\n", "|="),
    ("^=\n", "^="),
    ("<<=\n", "<<="),
    (">>=\n", ">>="),
    ("&^=\n", "&^="),
    ("&&\n", "&&"),
    ("||\n", "||"),
    ("<-\n", "<-"),
    ("++\n", "++ ;"),
    ("--\n", "-- ;"),
    ("==\n", "=="),
    ("<\n", "<"),
    (">\n", ">"),
    ("=\n", "="),
    ("!\n", "!"),
    ("!=\n", "!="),
    ("<=\n", "<="),
    (">=\n", ">="),
    (":=\n", ":="),
    ("...\n", "..."),
    ("(\n", "("),
    ("[\n", "["),
    ("{\n", "{"),
    (",\n", ","),
    (".\n", "."),
    (")\n", ") ;"),
    ("]\n", "] ;"),
    ("}\n", "} ;"),
    (";\n", ";"),
    (":\n", ":"),
    ("break\n", "break ;"),
    ("case\n", "case"),
    ("chan\n", "chan"),
    ("const\n", "const"),
    ("continue\n", "continue ;"),
    ("default\n", "default"),
    ("defer\n", "defer"),
    ("else\n", "else"),
    ("fallthrough\n", "fallthrough ;"),
    ("for\n", "for"),
    ("func\n", "func"),
    ("go\n", "go"),
    ("goto\n", "goto"),
    ("if\n", "if"),
    ("import\n", "import"),
    ("interface\n", "interface"),
    ("map\n", "map"),
    ("package\n", "package"),
    ("range\n", "range"),
    ("return\n", "return ;"),
    ("select\n", "select"),
    ("struct\n", "struct"),
    ("switch\n", "switch"),
    ("type\n", "type"),
    ("var\n", "var"),
    ("foo//comment\n", "IDENT COMMENT ;"),
    ("foo//comment", "IDENT COMMENT ;"),
    ("foo/*comment*/\n", "IDENT COMMENT ;"),
    ("foo/*\n*/", "IDENT COMMENT ;"),
    ("foo/*comment*/    \n", "IDENT COMMENT ;"),
    ("foo/*\n*/    ", "IDENT COMMENT ;"),
    ("foo    // comment\n", "IDENT COMMENT ;"),
    ("foo    // comment", "IDENT COMMENT ;"),
    ("foo    /*comment*/\n", "IDENT COMMENT ;"),
    ("foo    /*\n*/", "IDENT COMMENT ;"),
    (
        "foo    /*  */ /* \n */ bar/**/\n",
        "IDENT COMMENT COMMENT ; IDENT COMMENT ;",
    ),
    (
        "foo    /*0*/ /*1*/ /*2*/\n",
        "IDENT COMMENT COMMENT COMMENT ;",
    ),
    ("foo    /*comment*/    \n", "IDENT COMMENT ;"),
    (
        "foo    /*0*/ /*1*/ /*2*/    \n",
        "IDENT COMMENT COMMENT COMMENT ;",
    ),
    (
        "foo\t/**/ /*-------------*/       /*----\n*/bar       /*  \n*/baa\n",
        "IDENT COMMENT COMMENT COMMENT ; IDENT COMMENT ; IDENT ;",
    ),
    ("foo    /* an EOF terminates a line */", "IDENT COMMENT ;"),
    (
        "foo    /* an EOF terminates a line */ /*",
        "IDENT COMMENT COMMENT ;",
    ),
    (
        "foo    /* an EOF terminates a line */ //",
        "IDENT COMMENT COMMENT ;",
    ),
    (
        "package main\n\nfunc main() {\n\tif {\n\t\treturn /* */ }\n}\n",
        "package IDENT ; func IDENT ( ) { if { return COMMENT } ; } ;",
    ),
    ("package main", "package IDENT ;"),
];

/// Checks that `input` scans to the tokens `want` names. When comments are
/// skipped, the comments of `want` are skipped too.
fn assert_tokens(input: &str, want: &str, mode: Mode) {
    let (lexemes, _) = scan_all(input.as_bytes(), mode);
    let mut names = Vec::new();
    for lexeme in lexemes.iter().filter(|lexeme| lexeme.token != Token::Eof) {
        if lexeme.token == Token::Semicolon && lexeme.pos == lexeme.end {
            // An inserted semicolon sits at a newline or at the end.
            let at = usize::try_from(lexeme.pos).unwrap();
            let newline = input.as_bytes().get(at).is_none_or(|&byte| byte == b'\n');
            assert!(newline, "{}: semicolon at {at}", show(input.as_bytes()));
        }
        names.push(lexeme.token.as_str());
    }
    let want: Vec<&str> = want
        .split(' ')
        .filter(|&name| !name.is_empty() && (mode == Mode::ScanComments || name != "COMMENT"))
        .collect();
    assert_eq!(names, want, "{}", show(input.as_bytes()));
}

#[test]
fn semicolons_are_inserted_where_the_specification_says() {
    for &(input, want) in CASES {
        // An input that ends in newlines scans the same without them.
        let trimmed = input.trim_end_matches('\n');
        for length in trimmed.len()..=input.len() {
            let input = input.get(..length).unwrap();
            assert_tokens(input, want, Mode::SkipComments);
            assert_tokens(input, want, Mode::ScanComments);
        }
    }
}
