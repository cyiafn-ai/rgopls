//! The answers about a file against gopls's own.

use std::fmt::Write as _;

use gosyntax::ast::Pos;
use protocol::{Position, Range};

use super::File;
use super::folding::{Fold, Kind, ranges};

/// What gopls folds in the seed files of `tools/gofixtures` and in 300
/// short files of its own source after random edits.
const FOLDING: &[u8] = include_bytes!("folding.tsv");

/// The ranges as the recorder writes them: a space between two, each
/// with `c` after a comment and `i` after imports.
fn line(folds: &[Fold]) -> String {
    let mut line = String::new();
    for (i, fold) in folds.iter().enumerate() {
        let (start, end) = (fold.range.start, fold.range.end);
        let kind = match fold.kind {
            Kind::Region => "",
            Kind::Comment => "c",
            Kind::Imports => "i",
        };
        let space = if i == 0 { "" } else { " " };
        let (from, to) = (start.line, end.line);
        let (left, right) = (start.character, end.character);
        write!(line, "{space}{from}:{left}-{to}:{right}{kind}").unwrap();
    }
    line
}

/// The answer for the text of a record: what an editor that folds any
/// text gets, and what one that folds whole lines only gets.
fn folded(src: &[u8]) -> String {
    let file = File::parse(src);
    let any = line(&ranges(&file, false));
    let lines = line(&ranges(&file, true));
    format!("{any}\n{lines}")
}

#[test]
fn the_seeds_fold_as_in_gopls() {
    let compared = recorded::compare(FOLDING, folded);
    assert_eq!(compared, Ok(386));
}

#[test]
fn folding_agrees() {
    let count = recorded::compare_file("RGOPLS_FOLDING", folded).unwrap();
    assert!(count.is_none_or(|count| count >= 20_000), "{count:?}");
}

#[test]
fn a_place_one_byte_past_the_end_of_a_file_is_its_end() {
    let file = File::parse(b"package p\n\nvar x int");
    let (end, past, far) = (Pos::at(20), Pos::at(21), Pos::at(22));
    let last = Position {
        line: 2,
        character: 9,
    };
    let empty = Range {
        start: last,
        end: last,
    };
    assert_eq!(file.range(end, end), Some(empty));
    assert_eq!(file.range(end, past), Some(empty));
    assert_eq!(file.range(end, far), None);
    assert_eq!(file.range(Pos::NONE, end), None);
    assert_eq!(file.range(past, Pos::at(0)), None);
    assert_eq!(
        [Pos::at(0), Pos::at(10), end, past].map(|pos| file.line(pos)),
        [1, 2, 3, 3]
    );
    let starts = [0, 1, 2, 3, 4].map(|line| file.line_start(line));
    assert_eq!(
        starts,
        [
            None,
            Some(Pos::at(0)),
            Some(Pos::at(10)),
            Some(Pos::at(11)),
            None
        ]
    );
}
