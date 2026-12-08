//! `TestErrors`, `TestValid` and `TestInvalid`: upstream's sources with an
//! `ERROR` comment where the parser must report an error.
//!
//! This is `error_test.go` again. A comment of the form `/* ERROR "rx" */`
//! says that an error whose message matches `rx` is reported at the token
//! before the comment. `ERROR HERE` puts it just after that token, and
//! `ERROR AFTER` just after the comment.

use std::collections::BTreeMap;
use std::fs;

use goregexp::Regex;

use super::super::{Mode, Parsed, parse_file};
use super::{UPSTREAM, strings_of};
use crate::scanner::{self, Scanner, line_column};
use crate::token::Token;

/// How upstream writes an expected error.
const ERROR_COMMENT: &str = r#"^/\* *ERROR *(HERE|AFTER)? *"([^"]*)" *\*/$"#;

/// The expected errors that only identifier resolution reports, which is
/// not ported: the patterns, and how many sources have them.
const RESOLVER_ERRORS: [(&str, usize); 1] = [("e redeclared", 1)];

/// The expected errors of `src`: where each is, and the pattern its
/// message matches.
fn expected_errors(src: &[u8]) -> BTreeMap<u32, String> {
    let comment = Regex::new(ERROR_COMMENT).unwrap();
    let mut errors = BTreeMap::new();
    let mut scanner = Scanner::new(src, scanner::Mode::ScanComments);
    // Where the last token that is no comment and no inserted semicolon
    // starts, and where it ends.
    let (mut prev, mut here) = (0, 0);
    loop {
        let lexeme = scanner.scan();
        let text = scanner.text(lexeme);
        if lexeme.token == Token::Eof {
            return errors;
        }
        if lexeme.token != Token::Comment {
            if lexeme.pos != lexeme.end {
                (prev, here) = (lexeme.pos, lexeme.end);
            }
            continue;
        }
        let Some(groups) = comment.captures(text) else {
            continue;
        };
        let group = |index| groups.get(index).map(|span| &text[span.start..span.end]);
        let pos = match group(1) {
            Some(b"HERE") => here,
            Some(_) => lexeme.end,
            None => prev,
        };
        let pattern = String::from_utf8(group(2).unwrap().to_vec()).unwrap();
        errors.insert(pos, pattern);
    }
}

/// The errors of `parsed` without all but the first on each line, as
/// `scanner.ErrorList.RemoveMultiples` leaves them.
fn first_on_each_line(parsed: &Parsed) -> Vec<(u32, &str)> {
    let mut last_line = None;
    let mut errors = Vec::new();
    for error in &parsed.errors {
        let line = line_column(&parsed.lines, error.pos).line;
        if last_line != Some(line) {
            errors.push((error.pos, error.message.as_str()));
        }
        last_line = Some(line);
    }
    errors
}

/// Parses `src` as upstream's `checkErrors` does and returns what is
/// wrong: an error that is not expected, one whose message does not
/// match, and an expected one that is missing. An error that only
/// identifier resolution reports may be missing.
fn check_errors(name: &str, src: &[u8], expect_errors: bool) -> Vec<String> {
    let mode = Mode::DECLARATION_ERRORS | Mode::ALL_ERRORS;
    let parsed = parse_file(src, mode);
    let mut expected = if expect_errors {
        expected_errors(src)
    } else {
        BTreeMap::new()
    };
    let mut wrong = Vec::new();
    for (pos, message) in first_on_each_line(&parsed) {
        match expected.remove(&pos) {
            Some(pattern) if Regex::new(&pattern).unwrap().is_match(message.as_bytes()) => {}
            Some(pattern) => wrong.push(format!(
                "{name}: {pos}: {message:?} does not match {pattern:?}"
            )),
            None => wrong.push(format!("{name}: {pos}: unexpected error: {message}")),
        }
    }
    for (pos, pattern) in expected {
        if !RESOLVER_ERRORS
            .iter()
            .any(|&(resolver, _)| resolver == pattern)
        {
            wrong.push(format!("{name}: {pos}: no error matches {pattern:?}"));
        }
    }
    wrong
}

/// Checks every source of the table `table` of upstream's
/// `short_test.go`, which has `count` of them.
fn assert_short(table: &str, count: usize, expect_errors: bool) {
    let sources = strings_of("short_test.go", table);
    assert_eq!(sources.len(), count, "sources in {table}");
    let wrong: Vec<String> = sources
        .iter()
        .flat_map(|src| check_errors(&String::from_utf8_lossy(src), src, expect_errors))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn short_valid_sources_have_no_errors() {
    assert_short("valids", 100, false);
}

#[test]
fn short_invalid_sources_have_the_errors_their_comments_say() {
    assert_short("invalids", 66, true);
}

#[test]
fn testdata_sources_have_the_errors_their_comments_say() {
    let directory = format!("{UPSTREAM}/testdata");
    let mut checked = 0;
    let mut wrong = Vec::new();
    for entry in fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        let extension = path.extension().and_then(|extension| extension.to_str());
        if !matches!(extension, Some("src" | "go2")) {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        wrong.extend(check_errors(&name, &fs::read(&path).unwrap(), true));
        checked += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(checked, 22, "files in {directory}");
}

#[test]
fn resolver_errors_are_the_only_expected_errors_left_out() {
    for (pattern, count) in RESOLVER_ERRORS {
        let sources = strings_of("short_test.go", "invalids");
        let with_pattern = sources.iter().filter(|src| {
            expected_errors(src)
                .values()
                .any(|expected| expected == pattern)
        });
        assert_eq!(
            with_pattern.count(),
            count,
            "sources that expect {pattern:?}"
        );
    }
}
