//! A limit on how long a test waits for its work, so that work that
//! never ends fails the test instead of holding the gate.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Runs `work` on a thread of its own and returns its result, or `None`
/// when there is none after `limit` or the work panics.
///
/// Work that is late is left running: a test that asserts on the
/// result fails, and the process ends with its last test.
pub fn within<T, F>(limit: Duration, work: F) -> Option<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        // Nobody listens once the limit has passed.
        drop(sender.send(work()));
    });
    receiver.recv_timeout(limit).ok()
}

/// Compares as [`compare`](crate::compare) does, and reports work that
/// has not ended after `limit` as a failure: a mistake in what
/// `answer` calls may be a loop that never ends.
///
/// # Errors
///
/// Returns the report of `compare`, or one that names the limit where
/// the comparison is late or panics.
pub fn compare_within<F>(
    limit: Duration,
    recorded: &'static [u8],
    answer: F,
) -> Result<usize, String>
where
    F: FnMut(&[u8]) -> String + Send + 'static,
{
    within(limit, move || crate::compare(recorded, answer))
        .unwrap_or_else(|| Err(format!("no result within {limit:?}: a loop, or a panic")))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{compare_within, within};

    #[test]
    fn a_comparison_has_its_count_or_is_late() {
        let record = b"\"a\"\t\"A\"\n";
        let upper = |input: &[u8]| String::from_utf8_lossy(input).to_uppercase();
        assert_eq!(
            compare_within(Duration::from_secs(30), record, upper),
            Ok(1)
        );
        let (gate, waiting) = mpsc::channel::<()>();
        let stuck = move |_: &[u8]| waiting.recv().is_ok().to_string();
        let late = compare_within(Duration::from_millis(20), record, stuck);
        assert_eq!(
            late,
            Err("no result within 20ms: a loop, or a panic".to_owned())
        );
        drop(gate);
    }

    #[test]
    fn work_has_its_result_or_is_late() {
        assert_eq!(within(Duration::from_secs(30), || 6 * 7), Some(42));
        let (gate, waiting) = mpsc::channel::<()>();
        let late = within(Duration::from_millis(20), move || waiting.recv().is_ok());
        assert_eq!(late, None);
        drop(gate);
        let panics = within(Duration::from_secs(30), || -> u8 { panic!("on purpose") });
        assert_eq!(panics, None);
    }
}
