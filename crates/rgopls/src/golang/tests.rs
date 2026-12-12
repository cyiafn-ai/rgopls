//! The answers about a file against gopls's own.

use std::fmt::Write as _;

use gosyntax::ast::{Pos, go_name};
use gosyntax::parser::{Mode, parse_file};
use protocol::{Position, Range};

use super::File;
use super::enclosing::path;
use super::find::innermost;
use super::folding::{Fold, Kind, ranges};
use super::selection::{self, Unranged};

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

/// What gopls answers for selection ranges at a few places of the seed
/// files and of 300 short files of its own source after random edits,
/// where they have no syntax error.
const SELECTION: &[u8] = include_bytes!("selection.tsv");

/// The paths that enclose ten parts of each of the same files, syntax
/// errors or not, and every part of two short files.
const ENCLOSING: &[u8] = include_bytes!("enclosing.tsv");

/// The question of a record, a line of words and then the text.
pub(super) fn question(input: &[u8]) -> (&str, &[u8]) {
    let (words, src) = input.split_at(input.iter().position(|&b| b == b'\n').unwrap());
    let (_, src) = src.split_first().unwrap();
    (std::str::from_utf8(words).unwrap(), src)
}

/// The number Go prints for `pos`.
fn number(pos: Pos) -> usize {
    if pos.is_valid() { pos.offset() + 1 } else { 0 }
}

/// The paths of a record as the recorder writes them, a line for each
/// part that it asks about.
fn enclosed(input: &[u8]) -> String {
    let (words, src) = question(input);
    // The recorder asks Go's own parse, which mends nothing.
    let parsed = parse_file(src, Mode::ALL_ERRORS | Mode::PARSE_COMMENTS);
    let tree = &parsed.tree;
    let lines: Vec<String> = words
        .split(' ')
        .map(|word| {
            let (start, end) = word.split_once(':').unwrap();
            let place = |at: &str| Pos::at(at.parse().unwrap()).minus(1);
            let (start, end) = (place(start), place(end));
            let found = path(tree, src, start, end);
            let mut line = String::from(if found.exact { "exact" } else { "inexact" });
            for node in found.nodes {
                let name = go_name(tree, node);
                let (pos, end) = (number(tree.pos(node)), number(tree.end(node)));
                write!(line, " {name}:{pos}-{end}").unwrap();
            }
            line
        })
        .collect();
    lines.join("\n")
}

/// The selection ranges of a record as the recorder writes them.
fn selected(input: &[u8]) -> String {
    let (words, src) = question(input);
    let file = File::parse(src);
    let lines: Vec<String> = words
        .split(' ')
        .map(|word| {
            let (line, character) = word.split_once(':').unwrap();
            let at = Position {
                line: line.parse().unwrap(),
                character: character.parse().unwrap(),
            };
            match selection::ranges(&file, at) {
                Ok(ranges) => ranges
                    .iter()
                    .map(|r| {
                        let (start, end) = (r.start, r.end);
                        let (from, to) = (start.line, end.line);
                        format!("{from}:{}-{to}:{}", start.character, end.character)
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                Err(Unranged::Position(error)) => format!("error {error}"),
                Err(Unranged::Node) => "error unplaced".to_owned(),
            }
        })
        .collect();
    lines.join("\n")
}

#[test]
fn the_seeds_are_enclosed_as_in_go() {
    assert_eq!(recorded::compare(ENCLOSING, enclosed), Ok(408));
}

#[test]
fn enclosing_agrees() {
    let count = recorded::compare_file("RGOPLS_ENCLOSING", enclosed).unwrap();
    assert!(count.is_none_or(|count| count >= 20_000), "{count:?}");
}

#[test]
fn the_seeds_select_as_in_gopls() {
    assert_eq!(recorded::compare(SELECTION, selected), Ok(399));
}

#[test]
fn selection_agrees() {
    let count = recorded::compare_file("RGOPLS_SELECTION", selected).unwrap();
    assert!(count.is_none_or(|count| count >= 15_000), "{count:?}");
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

/// A part of the text is in the file up to its last byte, and in the
/// file alone where no node below holds it. A part that starts or
/// ends past the last byte is in nothing.
#[test]
fn a_part_past_the_end_of_a_file_is_in_no_node() {
    let src = b"package p\n\nvar a = 1\n";
    let file = File::parse(src);
    let len = src.len();
    let at = |offset: usize| Pos::at(u32::try_from(offset).unwrap());
    let nodes = |start, end| innermost(file.tree(), len, at(start), at(end)).len();
    // The file, the declaration, its one specification and the name.
    assert_eq!(nodes(15, 16), 4);
    assert_eq!([nodes(0, len), nodes(len, len)], [1, 1]);
    assert_eq!([nodes(0, len + 1), nodes(11, len + 1)], [0, 0]);
    assert_eq!(nodes(len + 1, len + 1), 0);
}
