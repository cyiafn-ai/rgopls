//! `TestLineDirectives`, `TestInvalidLineDirectives` and the scanning half of
//! `TestStdErrorHandler`.
//!
//! Upstream's tables give the position `go/token` reports once it has applied
//! the directives. The scanner only records directives, so `adjusted` below
//! applies them the way `go/token` does, file name included.

use std::path::{Component, Path, PathBuf};

use super::super::{Mode, Parts, Scanner, Span, line_column};
use super::{scan_all, scan_past_semicolons};
use crate::token::Token;

/// A piece of source that holds one token, and where `go/token` puts that
/// token: file name, line from 1, and column from 1 or 0 for unknown.
type Segment = (&'static str, &'static str, u32, u32);

const SEGMENTS: &[Segment] = &[
    ("  line1", "TestLineDirectives", 1, 3),
    ("\nline2", "TestLineDirectives", 2, 1),
    // Not at the start of its line, so not a directive.
    ("\nline3  //line File1.go:100", "TestLineDirectives", 3, 1),
    ("\nline4", "TestLineDirectives", 4, 1),
    ("\n//line File1.go:100\n  line100", "File1.go", 100, 0),
    ("\n//line  \t :42\n  line1", " \t ", 42, 0),
    ("\n//line File2.go:200\n  line200", "File2.go", 200, 0),
    ("\n//line foo\t:42\n  line42", "foo\t", 42, 0),
    // The next two are no directives, so the one before stays in force.
    ("\n //line foo:42\n  line43", "foo\t", 44, 0),
    ("\n//line foo 42\n  line44", "foo\t", 46, 0),
    ("\n//line /bar:42\n  line45", "/bar", 42, 0),
    ("\n//line ./foo:42\n  line46", "foo", 42, 0),
    (
        "\n//line a/b/c/File1.go:100\n  line100",
        "a/b/c/File1.go",
        100,
        0,
    ),
    ("\n//line c:\\bar:42\n  line200", "c:\\bar", 42, 0),
    (
        "\n//line c:\\dir\\File1.go:100\n  line201",
        "c:\\dir\\File1.go",
        100,
        0,
    ),
    // Without a column, a missing file name is the empty file name.
    ("\n//line :100\na1", "", 100, 0),
    ("\n//line bar:100\nb1", "bar", 100, 0),
    // With a column, a missing file name is the one in force.
    ("\n//line :100:10\nc1", "bar", 100, 10),
    ("\n//line foo:100:10\nd1", "foo", 100, 10),
    ("\n/*line :100*/a2", "", 100, 0),
    ("\n/*line bar:100*/b2", "bar", 100, 0),
    ("\n/*line :100:10*/c2", "bar", 100, 10),
    ("\n/*line foo:100:10*/d2", "foo", 100, 10),
    // The column counts on from the directive on its own line only.
    ("\n/*line foo:100:10*/    e2", "foo", 100, 14),
    ("\n/*line foo:100:10*/\n\nf2", "foo", 102, 1),
];

const DIRECTORY_SEGMENTS: &[Segment] = &[
    ("  line1", "TestLineDir/TestLineDirectives", 1, 3),
    (
        "\n//line File1.go:100\n  line100",
        "TestLineDir/File1.go",
        100,
        0,
    ),
    ("\n//line /bar:42\n  line42", "/bar", 42, 0),
];

/// A directive that sets the line, then an invalid directive: the message
/// for it, and the line and column `go/token` reports for the message.
const INVALID_SEGMENTS: &[Segment] = &[
    (
        "\n//line :1:1\n//line foo:42 extra text\ndummy",
        "invalid line number: 42 extra text",
        1,
        12,
    ),
    (
        "\n//line :2:1\n//line foobar:\ndummy",
        "invalid line number: ",
        2,
        15,
    ),
    (
        "\n//line :5:1\n//line :0\ndummy",
        "invalid line number: 0",
        5,
        9,
    ),
    (
        "\n//line :10:1\n//line :1:0\ndummy",
        "invalid column number: 0",
        10,
        11,
    ),
    // Here `foo` is part of the file name.
    (
        "\n//line :1:1\n//line :foo:0\ndummy",
        "invalid line number: 0",
        1,
        13,
    ),
];

/// A source and the name of the file it stands for.
struct Source<'src> {
    text: &'src str,
    name: &'src str,
}

/// The file name of a directive as `go/scanner` hands it to `go/token`:
/// cleaned, and relative to the directory of the scanned file.
fn file_name(source: &Source<'_>, written: Option<Span>) -> String {
    let Some(written) = written else {
        return source.name.to_owned();
    };
    let written = str::from_utf8(written.text(source.text.as_bytes())).unwrap();
    if written.is_empty() {
        return String::new();
    }
    let components = Path::new(written).components();
    let cleaned: PathBuf = components
        .filter(|part| *part != Component::CurDir)
        .collect();
    let directory = Path::new(source.name).parent().unwrap();
    directory.join(cleaned).to_str().unwrap().to_owned()
}

/// The position of `offset` after the directives are applied, as
/// `go/token`'s `File.PositionFor(pos, true)` computes it.
fn adjusted(source: &Source<'_>, parts: &Parts, offset: u32) -> (String, u32, u32) {
    let at = line_column(&parts.lines, offset);
    let in_force = parts
        .directives
        .iter()
        .rev()
        .find(|directive| directive.offset <= offset);
    let Some(directive) = in_force else {
        return (source.name.to_owned(), at.line + 1, at.column + 1);
    };
    let distance = at.line - line_column(&parts.lines, directive.offset).line;
    let column = if directive.column == 0 {
        0
    } else if distance == 0 {
        directive.column + (offset - directive.offset)
    } else {
        at.column + 1
    };
    let file = file_name(source, directive.file);
    (file, directive.line + distance, column)
}

fn assert_segments(segments: &[Segment], name: &str) {
    let text: String = segments.iter().map(|&(piece, ..)| piece).collect();
    let source = Source { text: &text, name };
    let mut scanner = Scanner::new(text.as_bytes(), Mode::SkipComments);
    let tokens: Vec<_> = segments
        .iter()
        .map(|_| scan_past_semicolons(&mut scanner))
        .collect();
    let parts = scanner.into_parts();
    for (&(piece, file, line, column), token) in segments.iter().zip(tokens) {
        assert_eq!(token.token, Token::Ident, "token of {piece}");
        let got = adjusted(&source, &parts, token.pos);
        assert_eq!(got, (file.to_owned(), line, column), "position in {piece}");
    }
    assert_eq!(parts.errors, [], "errors in {name}");
}

#[test]
fn line_directives_are_recorded_with_file_line_and_column() {
    assert_segments(SEGMENTS, "TestLineDirectives");
    assert_segments(DIRECTORY_SEGMENTS, "TestLineDir/TestLineDirectives");
}

#[test]
fn invalid_line_directives_are_reported_and_not_recorded() {
    let text: String = INVALID_SEGMENTS.iter().map(|&(piece, ..)| piece).collect();
    let name = "dir/TestInvalidLineDirectives";
    let source = Source { text: &text, name };
    let (_, parts) = scan_all(text.as_bytes(), Mode::SkipComments);
    let messages: Vec<&str> = parts
        .errors
        .iter()
        .map(|error| error.message.as_str())
        .collect();
    let want: Vec<&str> = INVALID_SEGMENTS
        .iter()
        .map(|&(_, message, ..)| message)
        .collect();
    assert_eq!(messages, want, "messages");
    for (error, &(_, message, line, column)) in parts.errors.iter().zip(INVALID_SEGMENTS) {
        let (_, got_line, got_column) = adjusted(&source, &parts, error.pos);
        assert_eq!(
            (got_line, got_column),
            (line, column),
            "position of {message}"
        );
    }
    assert_eq!(
        parts.directives.len(),
        INVALID_SEGMENTS.len(),
        "valid directives"
    );
}

/// The scanning half of `TestStdErrorHandler`. Sorting the errors by file
/// and line and keeping one per line works on positions with the directives
/// applied, which the scanner does not produce.
#[test]
fn every_illegal_character_is_one_error_under_any_directive() {
    let src = "@\n@ @\n//line File2:20\n@\n//line File2:1\n@ @\n//line File1:1\n@ @ @";
    let (lexemes, parts) = scan_all(src.as_bytes(), Mode::SkipComments);
    let illegal = lexemes
        .iter()
        .filter(|lexeme| lexeme.token == Token::Illegal)
        .count();
    assert_eq!(
        (illegal, parts.errors.len()),
        (9, 9),
        "illegal tokens and errors"
    );
    for error in &parts.errors {
        assert_eq!(error.message, "illegal character U+0040 '@'", "message");
    }
    let source = Source {
        text: src,
        name: "File1",
    };
    let files: Vec<_> = parts
        .directives
        .iter()
        .map(|directive| (file_name(&source, directive.file), directive.line))
        .collect();
    let want =
        [("File2", 20), ("File2", 1), ("File1", 1)].map(|(file, line)| (file.to_owned(), line));
    assert_eq!(files, want, "directives");
}

#[test]
fn a_directive_keeps_the_scanned_file_name_when_none_is_in_force() {
    let src = "//line :7:3\nx /*line :9:1*/ y\n//line :0:1\n/*line a:4*/";
    let (_, parts) = scan_all(src.as_bytes(), Mode::SkipComments);
    let got: Vec<_> = parts
        .directives
        .iter()
        .map(|directive| {
            (
                directive.offset,
                directive.file,
                directive.line,
                directive.column,
            )
        })
        .collect();
    // The last directive ends the source, so it describes no position.
    assert_eq!(got, [(12, None, 7, 3), (27, None, 9, 1)], "directives");
    let messages: Vec<&str> = parts
        .errors
        .iter()
        .map(|error| error.message.as_str())
        .collect();
    assert_eq!(messages, ["invalid line number: 0"], "errors");
}
