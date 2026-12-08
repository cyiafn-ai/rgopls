//! Many calls at once. An editor can send thousands of calls before the
//! first is answered, and the queue must find each by its id instead of
//! looking through all that wait.

use std::io;
use std::time::{Duration, Instant};

use super::super::{Conn, Id, Queue, Request};

/// How many calls wait at once.
const CALLS: i64 = 40_000;

/// How long all of them may take. They take a few hundredths of a
/// second, and tens of seconds when each one is looked for among the
/// others.
const LIMIT: Duration = Duration::from_secs(3);

#[test]
fn calls_that_wait_by_the_thousand_are_found_by_their_ids() {
    let conn = Conn::new(io::sink());
    let queue = Queue::new();
    let started = Instant::now();
    for id in 0..CALLS {
        let request = Request {
            id: Some(Id::number(id)),
            method: "x".into(),
            params: b"",
        };
        queue.accept(&conn, &request).unwrap();
        assert!(started.elapsed() < LIMIT, "{id} calls arrived");
    }
    for id in 0..CALLS {
        let job = queue.next_within(Duration::ZERO).unwrap();
        assert_eq!(job.id(), Some(&Id::number(id)));
        queue.finish(&conn, job, Ok(String::new())).unwrap();
        assert!(started.elapsed() < LIMIT, "{id} calls were answered");
    }
    assert!(queue.next_within(Duration::ZERO).is_none());
}
