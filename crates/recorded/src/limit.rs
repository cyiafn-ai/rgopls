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

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::within;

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
