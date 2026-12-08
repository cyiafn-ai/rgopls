//! The little of HTTP/1.1 that the transport needs: the head of a
//! message, and a body that comes in chunks, has a length, or runs to
//! the end of the connection.

use std::io::{self, BufRead, ErrorKind, Read, Write};

/// The longest line of a head or of a chunk's size that is read.
const LONGEST_LINE: u64 = 64 * 1024;

/// Reads one line without its line end.
fn line<R: BufRead>(input: &mut R) -> io::Result<String> {
    let mut line = Vec::new();
    input.take(LONGEST_LINE).read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// The first line and the headers of a request or of a response.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    /// The first line, without its line end.
    pub start: String,
    /// The name and the value of each header, in order.
    pub headers: Vec<[String; 2]>,
}

impl Head {
    /// Reads a head, up to and with the empty line that ends it.
    ///
    /// # Errors
    ///
    /// When the input ends first, or a header has no colon.
    pub fn read<R: BufRead>(input: &mut R) -> io::Result<Self> {
        let start = line(input)?;
        let mut headers = Vec::new();
        loop {
            let header = line(input)?;
            if header.is_empty() {
                return Ok(Self { start, headers });
            }
            let (name, value) = header.split_once(':').ok_or_else(|| {
                io::Error::new(ErrorKind::InvalidData, "a header without a colon")
            })?;
            headers.push([name.trim().to_owned(), value.trim().to_owned()]);
        }
    }

    /// The value of the first header named `name`, whatever the case of
    /// the name.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        let named = |[known, _]: &&[String; 2]| known.eq_ignore_ascii_case(name);
        self.headers.iter().find(named).map(|[_, value]| &**value)
    }

    /// The method and the target of a request.
    #[must_use]
    pub fn request(&self) -> Option<[&str; 2]> {
        let mut words = self.start.split(' ');
        Some([words.next()?, words.next()?])
    }

    /// The status of a response as Go's `Response.Status` has it, such as
    /// `404 Not Found`.
    #[must_use]
    pub fn status(&self) -> &str {
        self.start.split_once(' ').map_or("", |(_, status)| status)
    }

    /// Whether the status of a response is one of success.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.status().starts_with('2')
    }

    /// The words of the status of a response, such as `Not Found`.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.status()
            .split_once(' ')
            .map_or("", |(_, reason)| reason)
    }

    /// The length that the head announces for the body, or zero.
    #[must_use]
    pub fn content_length(&self) -> usize {
        let length = self.header("Content-Length");
        length.and_then(|length| length.parse().ok()).unwrap_or(0)
    }

    /// The body that follows this head on `input`.
    pub fn body<R: BufRead>(&self, input: R) -> Body<R> {
        let chunked = self
            .header("Transfer-Encoding")
            .is_some_and(|coding| coding.eq_ignore_ascii_case("chunked"));
        let framing = if chunked {
            Framing::Chunked
        } else if self.header("Content-Length").is_some() {
            Framing::Sized
        } else {
            Framing::ToEnd
        };
        Body {
            input,
            framing,
            left: self.content_length(),
        }
    }
}

/// How a body is told from what follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framing {
    /// It comes in chunks, each behind its size.
    Chunked,
    /// The last chunk has been read.
    Ended,
    /// The head said how long it is.
    Sized,
    /// It runs to the end of the connection.
    ToEnd,
}

/// The body of a message, read as the bytes that were sent.
#[derive(Debug)]
pub struct Body<R> {
    input: R,
    framing: Framing,
    /// The bytes left of the chunk, or of a body with a length.
    left: usize,
}

impl<R: BufRead> Body<R> {
    /// Reads the size of the next chunk. The last chunk has none, and
    /// nothing is read after it.
    fn next_chunk(&mut self) -> io::Result<()> {
        let size = line(&mut self.input)?;
        let digits = size.split(';').next().unwrap_or_default().trim();
        self.left = usize::from_str_radix(digits, 16)
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        if self.left == 0 {
            self.framing = Framing::Ended;
        }
        Ok(())
    }
}

impl<R: BufRead> Read for Body<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.framing == Framing::ToEnd {
            return self.input.read(buf);
        }
        if self.left == 0 && self.framing == Framing::Chunked {
            self.next_chunk()?;
        }
        let wanted = buf.len().min(self.left);
        let Some(room) = buf.get_mut(..wanted).filter(|room| !room.is_empty()) else {
            return Ok(0);
        };
        let count = self.input.read(room)?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        self.left -= count;
        if self.left == 0 && self.framing == Framing::Chunked {
            line(&mut self.input)?;
        }
        Ok(count)
    }
}

/// Writes `data` as one chunk of a body and sends it off. Empty data is
/// the last chunk, which ends the body.
///
/// # Errors
///
/// When the write fails.
pub fn write_chunk<W: Write>(out: &mut W, data: &[u8]) -> io::Result<()> {
    write!(out, "{:x}\r\n", data.len())?;
    out.write_all(data)?;
    out.write_all(b"\r\n")?;
    out.flush()
}
