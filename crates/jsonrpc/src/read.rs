//! Reading framed messages, as Go's header stream reads them.

use std::io::{BufRead, Read};

use gosyntax::literal::quote_bytes;
use gounicode::trim_space;

use crate::fault::ReadError;

/// The most memory a reader keeps between messages for the next body. A
/// larger body gets a larger buffer, which is given back afterwards.
const KEPT: usize = 1 << 20;

/// Reads messages from a stream where each one follows header lines, one
/// of which is `Content-Length`.
#[derive(Debug)]
pub struct Reader<R> {
    input: R,
    /// The header line being read.
    line: Vec<u8>,
    /// The body of the last message.
    body: Vec<u8>,
}

impl<R: BufRead> Reader<R> {
    /// A reader of `input`.
    pub const fn new(input: R) -> Self {
        Self {
            input,
            line: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Reads the next message and returns its body, which
    /// [`crate::decode()`] takes. The body is valid until the next read.
    ///
    /// # Errors
    ///
    /// Returns why there is no body, with the text of Go's error.
    /// [`ReadError::Closed`] is the ordinary end of a stream.
    pub fn read(&mut self) -> Result<&[u8], ReadError> {
        let length = self.headers()?;
        self.body.clear();
        self.body.shrink_to(KEPT);
        // A header can announce more than ever arrives, so the buffer
        // grows with what is read and not to what is announced.
        let got = Read::take(&mut self.input, length)
            .read_to_end(&mut self.body)
            .map_err(ReadError::Body)?;
        match u64::try_from(got) {
            Ok(0) => Err(ReadError::NoBody),
            Ok(got) if got == length => Ok(&self.body),
            _ => Err(ReadError::ShortBody),
        }
    }

    /// Reads header lines up to the empty one and returns the length of
    /// the body that follows.
    fn headers(&mut self) -> Result<u64, ReadError> {
        let mut length = 0;
        loop {
            self.line.clear();
            self.input
                .read_until(b'\n', &mut self.line)
                .map_err(ReadError::Header)?;
            if self.line.last() != Some(&b'\n') {
                return Err(ReadError::Closed);
            }
            let line = trim_space(&self.line);
            if line.is_empty() {
                break;
            }
            let Some(colon) = line.iter().position(|&byte| byte == b':') else {
                return Err(ReadError::Line(quote_bytes(line).into()));
            };
            let (name, value) = line.split_at(colon);
            if name == b"Content-Length" {
                length = content_length(trim_space(value.get(1..).unwrap_or_default()))?;
            }
        }
        if length == 0 {
            return Err(ReadError::NoLength);
        }
        Ok(length)
    }
}

/// The value of a `Content-Length` header: an integer of 32 bits above
/// zero, written as Go's `strconv.ParseInt` takes one in base ten, which
/// is also how the standard library takes one.
fn content_length(value: &[u8]) -> Result<u64, ReadError> {
    let parsed: Option<i32> = str::from_utf8(value)
        .ok()
        .and_then(|text| text.parse().ok());
    let Some(length) = parsed else {
        return Err(ReadError::Length(value.into()));
    };
    u64::try_from(length)
        .ok()
        .filter(|&length| length > 0)
        .ok_or(ReadError::NotPositive(length))
}

#[cfg(test)]
mod tests {
    use super::{KEPT, Reader};

    /// After a body of several megabytes the reader gives the memory
    /// back, and what it kept is still enough to read on.
    #[test]
    fn a_large_body_does_not_stay_in_memory() {
        let large = "z".repeat(4 * KEPT);
        let stream = format!(
            "Content-Length: {}\r\n\r\n{large}Content-Length: 2\r\n\r\n{{}}",
            large.len()
        );
        let mut reader = Reader::new(stream.as_bytes());
        assert_eq!(reader.read().map(<[u8]>::len).ok(), Some(4 * KEPT));
        assert!(reader.body.capacity() >= 4 * KEPT);
        assert_eq!(reader.read().ok(), Some(b"{}".as_slice()));
        assert!(reader.body.capacity() <= KEPT, "{}", reader.body.capacity());
    }
}
