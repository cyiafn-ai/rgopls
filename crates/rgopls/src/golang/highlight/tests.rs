//! The highlights of a selection against gopls's own.

use std::fmt::Write as _;

use gocheck::{Config, Importer, Source, check};
use gotypes::{PkgId, Store};
use protocol::{Position, Range};
use recorded::compare_partial;

use super::super::File;
use super::super::tests::question;
use super::{Highlight, Kind, Unlit, of};

/// What gopls highlights at every place of nine seed files, at a few
/// places of the folding and enclosing seeds and of 200 short files of
/// its own source after random edits, each file a package of its own
/// that can import nothing.
const HIGHLIGHT: &[u8] = include_bytes!("../highlight.tsv");

/// The importer of the recorder, which finds no package.
#[derive(Debug)]
struct Nothing;

impl Importer for Nothing {
    fn import(&self, _: &mut Store, _: &str, _: &str) -> Result<PkgId, String> {
        Err("no such package".to_owned())
    }
}

/// A selection as the recorder writes one.
fn selection(word: &str) -> Range {
    let place = |at: &str| {
        let (line, character) = at.split_once(':').unwrap();
        Position {
            line: line.parse().unwrap(),
            character: character.parse().unwrap(),
        }
    };
    let (start, end) = word.split_once('-').unwrap();
    Range {
        start: place(start),
        end: place(end),
    }
}

/// The highlights as the recorder writes them.
fn line(found: &[Highlight]) -> String {
    let mut line = String::new();
    for (i, one) in found.iter().enumerate() {
        let (start, end) = (one.range.start, one.range.end);
        let kind = match one.kind {
            Kind::Text => "Text",
            Kind::Read => "Read",
            Kind::Write => "Write",
        };
        let space = if i == 0 { "" } else { " " };
        let (from, to) = (start.line, end.line);
        let (left, right) = (start.character, end.character);
        write!(line, "{space}{from}:{left}-{to}:{right}={kind}").unwrap();
    }
    line
}

/// The answers for a record, a line for each selection, or `None` for
/// a text the checker declines.
fn highlighted(input: &[u8]) -> Option<String> {
    let (words, src) = question(input);
    let file = File::parse(src);
    let mut store = Store::new();
    let conf = Config {
        go_version: "go1.27",
        importer: Some(&Nothing),
        ..Config::default()
    };
    let source = Source {
        name: "h.go",
        src: file.src(),
        parsed: file.parsed(),
    };
    let checked = check(&mut store, &conf, "p", &[source]).ok()?;
    let lines: Vec<String> = words
        .split(' ')
        .map(
            |word| match of(&file, &checked.files[0], &store, selection(word)) {
                Ok(found) => line(&found),
                Err(Unlit::Position(error)) => format!("error {error}"),
                Err(Unlit::Node) => "error unplaced".to_owned(),
            },
        )
        .collect();
    Some(lines.join("\n"))
}

/// The checker declines 22 of the seeds, which have type parameters:
/// fewer as it grows, never more.
#[test]
fn the_seeds_are_highlighted_as_in_gopls() {
    let compared = compare_partial(HIGHLIGHT, highlighted).unwrap();
    assert_eq!(compared.records, 338);
    assert!(compared.unanswered <= 22, "{compared:?}");
}

#[test]
fn highlight_agrees() {
    let Some(recorded) = recorded::file("RGOPLS_HIGHLIGHT").unwrap() else {
        return;
    };
    let compared = compare_partial(&recorded, highlighted).unwrap();
    assert!(compared.records >= 3_000, "{compared:?}");
    assert!(compared.unanswered * 20 <= compared.records, "{compared:?}");
}
