//! Messages: the comparison with Go's `DecodeMessage` and `json.Marshal`.

use gosyntax::literal::quote;

use super::super::decode;
use super::{marshalled, parts};

/// The answer for a message in the form that `tools/gofixtures` writes for
/// Go: the error, or the parts of the message and the bytes it is written
/// with.
fn answer(body: &[u8]) -> String {
    match decode(body) {
        Ok(message) => format!("{} {}", parts(&message), marshalled(&message)),
        Err(error) => format!("error {}", quote(&error.to_string())),
    }
}

/// Every seed of the recorder gets the answer Go gave. The file is written
/// by `tools/gofixtures` with `-seeds`.
#[test]
fn the_seeds_get_the_answers_of_go() {
    let recorded = include_bytes!("messages.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(150));
}

/// With `JSONRPC_MESSAGES` naming the file that `tools/gofixtures` writes,
/// every message there gets the answer Go gave.
#[test]
fn messages_agree_with_go() {
    let count = recorded::compare_file("JSONRPC_MESSAGES", answer).unwrap();
    assert!(count.is_none_or(|count| count > 100_000), "{count:?}");
}
