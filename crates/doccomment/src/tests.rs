//! The package against Go's `go/doc/comment`: what a Go program records
//! for the comments of Go's own tests and for random texts.

use gosyntax::literal::quote_bytes;

use super::parse;

/// Go's answers for the sections of its testdata files and for the texts
/// that `tools/gofixtures` lists.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// Go's Markdown for the same texts, with the printer gopls sets up.
const MARKDOWN: &[u8] = include_bytes!("markdown.tsv");

/// The comment in standard form, quoted as the recorder quotes Go's.
fn answer(text: &[u8]) -> String {
    quote_bytes(&parse(text).comment())
}

/// The comment as Markdown, quoted as the recorder quotes Go's.
fn markdown(text: &[u8]) -> String {
    quote_bytes(&parse(text).markdown(b"pkg.go.dev"))
}

#[test]
fn the_seeds_come_out_as_go_formats_them() {
    assert_eq!(recorded::compare(SEEDS, answer), Ok(1322));
}

#[test]
fn the_seeds_come_out_as_the_markdown_of_go() {
    assert_eq!(recorded::compare(MARKDOWN, markdown), Ok(1322));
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
