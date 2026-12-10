//! Results too deep for Go's encoder of JSON, which gopls then does not
//! send: Go refuses a value more than 10,000 levels deep, and the
//! response puts the result one level deeper.

use std::time::Duration;

use recorded::Wire;

use super::super::{Conn, Id, Queue, Request};

/// What `finish` makes of a call whose result is `depth` arrays deep:
/// what it says to log, and the bytes it sent.
fn finished(depth: usize) -> (Option<&'static str>, usize) {
    let (wire, sent) = Wire::new();
    let conn = Conn::new(wire);
    let queue = Queue::new();
    let request = Request {
        id: Some(Id::number(1)),
        method: "x".into(),
        params: b"",
    };
    queue.accept(&conn, &request).unwrap();
    let job = queue.next_within(Duration::ZERO).unwrap();
    let result = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let said = queue.finish(&conn, job, Ok(result)).unwrap();
    (said, sent.try_iter().map(|bytes| bytes.len()).sum())
}

#[test]
fn a_result_too_deep_for_go_is_not_sent_and_gopls_words_are_given() {
    let (said, sent) = finished(9_999);
    assert_eq!((said, sent > 20_000), (None, true));
    let (said, sent) = finished(10_000);
    assert_eq!(sent, 0);
    assert!(said.unwrap().contains("*jsonrpc2.Response"), "{said:?}");
    let (said, sent) = finished(10_001);
    let words = "jsonrpc2 async message delivery failed: exceeded max depth";
    assert_eq!((said, sent), (Some(words), 0));
}
