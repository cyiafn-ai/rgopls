//! The seeds of the recorder in which an editor asks for workspace
//! symbols, with the answers of gopls.

use super::refused::{Refused, compared};

/// Every seed in which an editor asks a few queries with the
/// matchers `FastFuzzy` and `Fuzzy` in each style and scope.
#[test]
fn the_seeds_with_workspace_symbols_get_the_answers_of_gopls() {
    let recorded = include_bytes!("sought.tsv");
    assert_eq!(compared(recorded), (Ok(12), Refused::new()));
}

/// Every seed in which an editor asks a few queries with the
/// matchers that match exactly, in each style and scope.
#[test]
fn the_seeds_with_exact_workspace_symbols_get_the_answers_of_gopls() {
    let recorded = include_bytes!("soughtc.tsv");
    assert_eq!(compared(recorded), (Ok(12), Refused::new()));
}

/// Every seed in which an editor asks every query with the default
/// settings, in the workspace and in all packages.
#[test]
fn every_query_gets_the_workspace_symbols_of_gopls() {
    let recorded = include_bytes!("soughtq.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// Every seed in which an editor asks every query with the fuzzy
/// matcher, and with the tests of the package listed.
#[test]
fn every_query_gets_the_fuzzy_symbols_and_test_symbols_of_gopls() {
    let recorded = include_bytes!("soughtf.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// Every seed in which an editor asks with other files open, with
/// directory filters, after changes, before a view and with two
/// folders.
#[test]
fn workspace_symbols_in_other_states_are_those_of_gopls() {
    let recorded = include_bytes!("soughtx.tsv");
    assert_eq!(compared(recorded), (Ok(13), Refused::new()));
}
