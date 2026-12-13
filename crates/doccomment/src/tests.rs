//! The package against Go's `go/doc/comment`: what a Go program records
//! for the comments of Go's own tests and for random texts.

use gosyntax::literal::quote_bytes;

use super::{parse, synopsis};

/// Go's answers for the sections of its testdata files and for the texts
/// that `tools/gofixtures` lists.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// Go's Markdown for the same texts, with the printer gopls sets up.
const MARKDOWN: &[u8] = include_bytes!("markdown.tsv");

/// Go's `doc.Synopsis` for the same texts.
const SYNOPSIS: &[u8] = include_bytes!("synopsis.tsv");

/// The comment in standard form, quoted as the recorder quotes Go's.
fn answer(text: &[u8]) -> String {
    quote_bytes(&parse(text).comment())
}

/// The comment as Markdown, quoted as the recorder quotes Go's.
fn markdown(text: &[u8]) -> String {
    quote_bytes(&parse(text).markdown(b"pkg.go.dev"))
}

/// The first sentence, quoted as the recorder quotes Go's.
fn first(text: &[u8]) -> String {
    quote_bytes(&synopsis(text))
}

#[test]
fn the_seeds_have_the_first_sentence_of_go() {
    assert_eq!(recorded::compare(SYNOPSIS, first), Ok(1373));
}

#[test]
fn synopsis_fixtures_agree_with_go() {
    let count = recorded::compare_file("DOCCOMMENT_SYNOPSIS", first).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}

#[test]
fn the_seeds_come_out_as_go_formats_them() {
    assert_eq!(recorded::compare(SEEDS, answer), Ok(1373));
}

#[test]
fn the_seeds_come_out_as_the_markdown_of_go() {
    assert_eq!(recorded::compare(MARKDOWN, markdown), Ok(1373));
}

#[test]
fn markdown_fixtures_agree_with_go() {
    let count = recorded::compare_file("DOCCOMMENT_MARKDOWN", markdown).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("DOCCOMMENT_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}
