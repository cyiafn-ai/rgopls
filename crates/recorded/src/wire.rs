//! A writer whose writes a test reads, for a test that is the other end
//! of a connection.

use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, Sender};

/// A writer that hands every write to the test, one buffer per write.
///
/// What writes a whole message with one call, as a connection writes a
/// frame, gives the test one message per buffer.
#[derive(Debug)]
pub struct Wire(Sender<Vec<u8>>);

impl Wire {
    /// A writer, and where the test gets what is written. A write fails
    /// with `BrokenPipe` once that receiver is dropped.
    #[must_use]
    pub fn new() -> (Self, Receiver<Vec<u8>>) {
        let (sender, written) = mpsc::channel();
        (Self(sender), written)
    }
}

impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.0.send(buf.to_vec()).is_err() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{ErrorKind, Write as _};

    use super::Wire;

    #[test]
    fn every_write_is_one_buffer_until_the_reader_is_gone() {
        let (mut wire, written) = Wire::new();
        wire.write_all(b"one").unwrap();
        wire.write_all(b"two").unwrap();
        assert_eq!(written.try_iter().collect::<Vec<_>>(), [b"one", b"two"]);
        drop(written);
        let kind = wire.write(b"three").map_err(|error| error.kind());
        assert_eq!(kind, Err(ErrorKind::BrokenPipe));
    }
}
