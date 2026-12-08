//! Streams of framed messages: the comparison with Go's header stream.

use gosyntax::literal::quote_bytes;

use super::super::{ReadError, Reader, decode};
use super::parts;

/// The answer for a stream in the form that `tools/gofixtures` writes for
/// Go: a line with the parts of each message read, and then the error
/// that ended the reading.
fn answer(stream: &[u8]) -> String {
    let mut reader = Reader::new(stream);
    let mut answer = String::new();
    loop {
        let error = match reader.read() {
            Ok(body) => match decode(body) {
                Ok(message) => {
                    answer.push_str(&parts(&message));
                    answer.push('\n');
                    continue;
                }
                Err(error) => error.to_string().into_bytes(),
            },
            // Go's text has the bytes of the value as they are.
            Err(ReadError::Length(value)) => {
                [b"failed parsing Content-Length: ".as_slice(), &value].concat()
            }
            Err(error) => error.to_string().into_bytes(),
        };
        answer.push_str("error ");
        answer.push_str(&quote_bytes(&error));
        return answer;
    }
}

/// Every seed of the recorder gets the answer Go gave. The file is written
/// by `tools/gofixtures` with `-frames -seeds`.
#[test]
fn the_seeds_get_the_answers_of_go() {
    let recorded = include_bytes!("frames.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(66));
}

/// With `JSONRPC_FRAMES` naming the file that `tools/gofixtures` writes
/// with `-frames`, every stream there gets the answer Go gave.
#[test]
fn frames_agree_with_go() {
    let count = recorded::compare_file("JSONRPC_FRAMES", answer).unwrap();
    assert!(count.is_none_or(|count| count > 50_000), "{count:?}");
}
