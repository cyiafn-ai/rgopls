//! The seeds of the recorder in which an editor asks for
//! implementations, with the answers of gopls.

use super::sessions::answer;
use crate::serve::implementation::ODD;

/// What gopls says where an answer is a place it cannot name, the
/// `func` of a method in an interface: an offset in its own set of
/// files, which no other server can know, follows.
const UNPLACED: &str = "start: pos 0 is not in range [";

/// The recorded `text` with each of gopls's errors for an answer it
/// cannot place, up to the end of the file's name, put as rgopls
/// words it.
fn placed_as_refused(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest
        .windows(UNPLACED.len())
        .position(|window| window == UNPLACED.as_bytes())
    {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(ODD.as_bytes());
        let after = &rest[at..];
        let end = after
            .iter()
            .position(|&byte| byte == b'\\')
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    out.extend_from_slice(rest);
    out
}

/// Every seed in which an editor asks for implementations: at every
/// token of the files of the folder `defs` and of a file with each
/// kind of query (interfaces with value and pointer methods, an
/// embedded interface, promoted methods, a type that implements
/// `error`, generic types and interfaces, an empty interface, a type
/// in a function, function types, function literals, dynamic and
/// static calls), with the package's test variant, with ranges over
/// several nodes and of files of other kinds. At the `func` of a
/// method whose signature an interface's method has gopls fails to
/// place that method, and rgopls refuses by name.
#[cfg(unix)]
#[test]
fn the_seeds_with_implementations_get_the_answers_of_gopls() {
    let recorded = placed_as_refused(include_bytes!("implemented.tsv"));
    assert_eq!(recorded::compare_on(8, &recorded, answer), Ok(13));
}

/// Every seed in which an editor asks for implementations across two
/// packages, at every token of a file of types and of a library of
/// interfaces whose methods differ from theirs in one part each: the
/// search of the other package by fingerprints, and of its own by
/// the types.
#[cfg(unix)]
#[test]
fn the_seeds_with_implementations_across_packages_get_the_answers_of_gopls() {
    let recorded = placed_as_refused(include_bytes!("implacross.tsv"));
    assert_eq!(recorded::compare_on(8, &recorded, answer), Ok(12));
}
