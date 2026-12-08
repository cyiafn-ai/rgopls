//! Scans every Go file of the vendored gopls marker tests and checks what
//! must hold for any input: the scanner ends, lexemes are in order and in
//! bounds, and every byte is in a lexeme or is white space.

use std::fs;
use std::path::PathBuf;

use super::super::{Lexeme, Mode};
use super::{scan_all, show};
use crate::token::Token;

/// The directory of the marker tests, which are txtar archives.
const MARKER_TESTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/gopls/marker/testdata"
);

/// Every file under [`MARKER_TESTS`].
fn marker_archives() -> Vec<PathBuf> {
    let mut pending = vec![PathBuf::from(MARKER_TESTS)];
    let mut archives = Vec::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            let entries = fs::read_dir(&path).unwrap();
            pending.extend(entries.map(|entry| entry.unwrap().path()));
        } else {
            archives.push(path);
        }
    }
    archives
}

/// `src` from `start` up to `end`.
fn between(src: &[u8], start: u32, end: u32) -> &[u8] {
    &src[usize::try_from(start).unwrap()..usize::try_from(end).unwrap()]
}

/// Checks the lexemes of `src`, scanned with comments, against the
/// invariants. `name` identifies the file in a failure.
fn assert_covers(name: &str, src: &[u8], lexemes: &[Lexeme]) {
    let length = u32::try_from(src.len()).unwrap();
    let mut covered = 0;
    for lexeme in lexemes {
        let (pos, end) = (lexeme.pos, lexeme.end);
        assert!(
            pos <= end && end <= length,
            "{name}: {pos}..{end} is out of bounds"
        );
        if lexeme.token == Token::Semicolon && pos == end {
            // An inserted semicolon is at a newline, which can be inside the
            // comment before it, or at the end.
            let newline = pos == length || between(src, pos, pos + 1) == b"\n";
            assert!(newline, "{name}: inserted semicolon at {pos}");
            continue;
        }
        assert!(covered <= pos, "{name}: {pos} is before {covered}");
        let gap = between(src, covered, pos);
        let gap = gap
            .strip_prefix("\u{feff}".as_bytes())
            .filter(|_| covered == 0)
            .unwrap_or(gap);
        let blank = gap.iter().all(|byte| b" \t\r\n".contains(byte));
        assert!(blank, "{name}: {} at {covered} is in no lexeme", show(gap));
        assert!(
            pos < end || lexeme.token == Token::Eof,
            "{name}: empty lexeme at {pos}"
        );
        covered = end;
    }
    assert_eq!(covered, length, "{name}: the scan stops early");
}

#[test]
fn every_go_file_of_the_marker_tests_is_covered_by_its_lexemes() {
    let mut scanned = 0;
    for path in marker_archives() {
        let data = fs::read(&path).unwrap();
        let archive = txtar::parse(&data);
        for file in archive
            .files
            .iter()
            .filter(|file| file.name.ends_with(".go"))
        {
            let name = format!("{} in {}", file.name, path.display());
            let (lexemes, parts) = scan_all(&file.data, Mode::ScanComments);
            assert_covers(&name, &file.data, &lexemes);
            let mut line_starts = parts.lines.iter().skip(1);
            let after_newlines =
                line_starts.all(|&start| between(&file.data, start - 1, start) == b"\n");
            assert!(
                parts.lines.is_sorted() && after_newlines,
                "{name}: line starts"
            );
            // Skipping comments changes nothing else.
            let (skipped, skipped_parts) = scan_all(&file.data, Mode::SkipComments);
            let kept: Vec<_> = lexemes
                .into_iter()
                .filter(|lexeme| lexeme.token != Token::Comment)
                .collect();
            assert!(
                skipped == kept && skipped_parts == parts,
                "{name}: skipping comments"
            );
            scanned += 1;
        }
    }
    assert_eq!(scanned, 1848, "the number of Go files in the marker tests");
}
