//! Every regular expression in the vendored gopls marker tests compiles.

use std::fs;
use std::path::Path;

use gosyntax::literal;
use gosyntax::scanner::{Lexeme, Mode, Scanner};
use gosyntax::token::Token;

use crate::Regex;

/// The markers whose second argument is a pattern even without `re`.
const PATTERN_SECOND: [&[u8]; 3] = [b"diag", b"quickfix", b"quickfixerr"];

/// A token of a line of test notes, with its text.
struct Piece<'n> {
    lexeme: Lexeme,
    text: &'n [u8],
}

/// The tokens of one line of test notes.
fn pieces(note: &[u8]) -> Vec<Piece<'_>> {
    let mut scanner = Scanner::new(note, Mode::SkipComments);
    let mut found = Vec::new();
    loop {
        let lexeme = scanner.scan();
        if lexeme.token == Token::Eof {
            return found;
        }
        let text = scanner.text(lexeme);
        found.push(Piece { lexeme, text });
    }
}

/// The index of the second argument of the call whose `(` is at `open`.
fn second_argument(pieces: &[Piece<'_>], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, piece) in pieces.iter().enumerate().skip(open) {
        let token = piece.lexeme.token;
        if matches!(token, Token::Lparen | Token::Lbrack | Token::Lbrace) {
            depth += 1;
        } else if matches!(token, Token::Rparen | Token::Rbrack | Token::Rbrace) {
            depth = depth.checked_sub(1)?;
        } else if token == Token::Comma && depth == 1 {
            return Some(index + 1);
        }
    }
    None
}

/// The patterns in one line of test notes: each string that directly
/// follows `re`, and the second argument of a marker in
/// [`PATTERN_SECOND`] when it is a plain string.
fn patterns(note: &[u8]) -> Vec<String> {
    let pieces = pieces(note);
    let mut strings = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let next = pieces.get(index + 1);
        let glued = next.is_some_and(|after| after.lexeme.pos == piece.lexeme.end);
        if piece.lexeme.token != Token::Ident || !glued {
            continue;
        }
        if piece.text == b"re" {
            strings.push(index + 1);
        } else if PATTERN_SECOND.contains(&piece.text) {
            strings.extend(second_argument(&pieces, index + 1));
        }
    }
    strings.sort_unstable();
    let unquoted = strings.into_iter().filter_map(|index| {
        let piece = pieces.get(index)?;
        let text = str::from_utf8(piece.text).ok()?;
        let value = literal::unquote(text).ok()?;
        (piece.lexeme.token == Token::String).then(|| value.into_owned())
    });
    unquoted.collect()
}

#[test]
fn patterns_are_found_in_notes() {
    let note = br#"diag("x", re"a\\.b"), loc(here, re`c(d)`), diag(re"e", "f[0-9]"), quickfix(h, "i|j", k)"#;
    assert_eq!(
        patterns(note),
        [r"a\.b", "c(d)", "e", "f[0-9]", "i|j"],
        "patterns"
    );
}

#[test]
fn every_pattern_of_the_marker_tests_compiles() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/gopls/marker/testdata"
    );
    let mut compiled = 0;
    for path in txtar::files_under(Path::new(root)).unwrap() {
        let data = fs::read(&path).unwrap();
        let archive = txtar::parse(&data);
        let lines = archive
            .files
            .iter()
            .flat_map(|file| file.data.split(|&byte| byte == b'\n'));
        let notes = lines.filter_map(|line| {
            let at = line.windows(3).position(|window| window == b"//@")?;
            line.get(at + 3..)
        });
        for pattern in notes.flat_map(patterns) {
            let regex = Regex::new(&pattern);
            assert!(regex.is_ok(), "{}: {pattern:?}: {regex:?}", path.display());
            compiled += 1;
        }
    }
    assert!(compiled > 1000, "only {compiled} patterns found");
}
