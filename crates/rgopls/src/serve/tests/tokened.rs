//! The seeds of the recorder in which an editor asks for semantic
//! tokens, with the answers of gopls.

use super::refused::{Refused, compared};

/// Every seed in which an editor asks for the tokens of four files,
/// whole and in parts at each line: one with a token of every kind,
/// a broken one, and two of interfaces and types.
#[test]
fn the_seeds_with_semantic_tokens_get_the_answers_of_gopls() {
    let recorded = include_bytes!("tokened.tsv");
    assert_eq!(compared(recorded), (Ok(10), Refused::new()));
}

/// Every seed in which an editor asks for the tokens of four more
/// files, with settings that turn kinds and modifiers off, with fewer
/// kinds asked for, and of files on disk and of other kinds. The file
/// of package `unsafe` is in a package that is not checked here.
#[test]
fn more_seeds_with_semantic_tokens_get_the_answers_of_gopls() {
    let recorded = include_bytes!("tokenedt.tsv");
    let unchecked = "checking the types of packages is not built yet".to_owned();
    assert_eq!(
        compared(recorded),
        (Ok(17), Refused::from([(unchecked, 1)]))
    );
}
