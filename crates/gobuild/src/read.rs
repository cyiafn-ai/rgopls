//! The start of a source file: a port of the reader in Go's
//! `go/build/read.go`.
//!
//! Go reads a file only as far as it must to know whether the file is
//! part of the build and what it imports. For a Go file that is the
//! package clause and the imports, and for any other source the comments
//! at its top. The reader knows just enough of Go's syntax to find where
//! those end, and leaves judging them to the parser.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Why the start of a file cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadFault {
    /// A NUL byte.
    Nul,
    /// What is there is not the start of a source file.
    Syntax,
}

impl Display for ReadFault {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Nul => "unexpected NUL in input",
            Self::Syntax => "syntax error",
        })
    }
}

impl Error for ReadFault {}

/// Whether `byte` can be part of an identifier. Every byte of a
/// character that is not ASCII counts.
const fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// A reader of bytes with one byte of lookahead.
struct Reader<'a> {
    source: &'a [u8],
    /// How many bytes were read.
    read: usize,
    /// The byte read ahead, or 0 for none.
    peek: u8,
    /// The first thing that went wrong. Every byte reads as 0 after it.
    fault: Option<ReadFault>,
    eof: bool,
    /// The string literals read, with their quotes.
    strings: Vec<&'a [u8]>,
}

impl<'a> Reader<'a> {
    const fn syntax_error(&mut self) {
        if self.fault.is_none() {
            self.fault = Some(ReadFault::Syntax);
        }
    }

    fn read_byte(&mut self) -> u8 {
        let Some(&byte) = self.source.get(self.read) else {
            self.eof = true;
            return 0;
        };
        self.read += 1;
        if byte == 0 && self.fault.is_none() {
            self.fault = Some(ReadFault::Nul);
        }
        byte
    }

    /// The next byte, without taking it. With `skip_space` it is the next
    /// byte that is not white space, a semicolon or part of a comment.
    fn peek_byte(&mut self, skip_space: bool) -> u8 {
        if self.fault.is_some() {
            return 0;
        }
        let mut byte = self.peek;
        if byte == 0 {
            byte = self.read_byte();
        }
        while skip_space && self.fault.is_none() && !self.eof {
            match byte {
                b' ' | b'\x0c' | b'\t' | b'\r' | b'\n' | b';' => {}
                b'/' => self.skip_comment(),
                _ => break,
            }
            byte = self.read_byte();
        }
        self.peek = byte;
        byte
    }

    /// What is still to be read.
    fn rest(&self) -> &'a [u8] {
        self.source.get(self.read..).unwrap_or_default()
    }

    /// Reads the rest of a comment whose `/` was read. Most of what Go
    /// reads of a file is comments, so they are searched, not read byte
    /// by byte.
    fn skip_comment(&mut self) {
        let byte = self.read_byte();
        if byte == b'*' {
            return self.skip_block_comment();
        }
        if byte != b'/' {
            return self.syntax_error();
        }
        let rest = self.rest();
        let line_end = rest.iter().position(|&byte| byte == b'\n' || byte == 0);
        self.read += line_end.unwrap_or(rest.len());
        // The newline, the NUL byte or the end of the file.
        self.read_byte();
    }

    /// Reads the rest of a comment whose `/*` was read. The end of the
    /// file inside it is a mistake.
    fn skip_block_comment(&mut self) {
        let rest = self.rest();
        let mut before = 0;
        let stop = rest.iter().position(|&byte| {
            let closes = before == b'*' && byte == b'/';
            before = byte;
            closes || byte == 0
        });
        self.read += stop.unwrap_or(rest.len());
        // The slash, the NUL byte or the end of the file.
        if self.read_byte() != b'/' {
            self.syntax_error();
        }
    }

    fn next_byte(&mut self, skip_space: bool) -> u8 {
        let byte = self.peek_byte(skip_space);
        self.peek = 0;
        byte
    }

    fn read_keyword(&mut self, keyword: &[u8]) {
        self.peek_byte(true);
        for &byte in keyword {
            if self.next_byte(false) != byte {
                self.syntax_error();
                return;
            }
        }
        if is_ident(self.peek_byte(false)) {
            self.syntax_error();
        }
    }

    fn read_ident(&mut self) {
        if !is_ident(self.peek_byte(true)) {
            self.syntax_error();
            return;
        }
        while is_ident(self.peek_byte(false)) {
            self.peek = 0;
        }
    }

    /// Keeps the string literal from `start` to the byte read last.
    fn keep_string(&mut self, start: usize) {
        // One allocation for the imports of most files.
        if self.strings.is_empty() {
            self.strings.reserve(16);
        }
        let literal = self.source.get(start..self.read);
        self.strings.push(literal.unwrap_or_default());
    }

    fn read_string(&mut self) {
        let quote = self.next_byte(true);
        if quote != b'`' && quote != b'"' {
            self.syntax_error();
            return;
        }
        let start = self.read.saturating_sub(1);
        while self.fault.is_none() {
            let byte = self.next_byte(false);
            if byte == quote {
                self.keep_string(start);
                break;
            }
            if self.eof || (quote == b'"' && byte == b'\n') {
                self.syntax_error();
            }
            if quote == b'"' && byte == b'\\' {
                self.next_byte(false);
            }
        }
    }

    /// Reads one import: a name or a dot, if there is one, and a path.
    fn read_import(&mut self) {
        let byte = self.peek_byte(true);
        if byte == b'.' {
            self.peek = 0;
        } else if is_ident(byte) {
            self.read_ident();
        }
        self.read_string();
    }

    /// The import declarations, one after the other.
    fn read_imports(&mut self) {
        while self.peek_byte(true) == b'i' {
            self.read_keyword(b"import");
            if self.peek_byte(true) != b'(' {
                self.read_import();
                continue;
            }
            self.next_byte(false);
            while self.peek_byte(true) != b')' && self.fault.is_none() {
                self.read_import();
            }
            self.next_byte(false);
        }
    }

    /// What was read, without the byte read ahead.
    fn taken(&self) -> Result<&'a [u8], ReadFault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        let ahead = usize::from(!self.eof);
        Ok(self
            .source
            .get(..self.read.saturating_sub(ahead))
            .unwrap_or_default())
    }
}

/// `source` without the byte order mark that may start it.
pub fn without_mark(source: &[u8]) -> &[u8] {
    source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(source)
}

fn reader(source: &[u8]) -> Reader<'_> {
    Reader {
        source: without_mark(source),
        read: 0,
        peek: 0,
        fault: None,
        eof: false,
        strings: Vec::new(),
    }
}

/// The white space and comments that `source` starts with: what Go reads
/// of a source file that is not Go.
///
/// # Errors
///
/// When they hold a NUL byte, a comment does not end, or a `/` starts
/// none.
pub fn comments(source: &[u8]) -> Result<&[u8], ReadFault> {
    let mut reader = reader(source);
    reader.peek_byte(true);
    reader.taken()
}

/// What Go reads of a Go file.
#[derive(Debug, PartialEq, Eq)]
pub struct GoHeader<'a> {
    /// The start of the file, to the end of its imports: what Go gives
    /// to the parser. For a file that does not start as a Go file does,
    /// it is the whole file, and the parser says what is wrong with it.
    pub text: &'a [u8],
    /// The string literals of the imports, with their quotes, as far as
    /// the file starts as a Go file does. The parser may read the same
    /// text in another way.
    pub strings: Vec<&'a [u8]>,
    /// Whether the file does not start as a Go file does and has a NUL
    /// byte after that place. The reader of `go/build` does not mind.
    /// The reader of the module loader does.
    pub nul_follows: bool,
}

/// Reads the start of the Go file `source`, to the end of its imports.
///
/// # Errors
///
/// When there is a NUL byte before anything else is wrong.
pub fn go_header(source: &[u8]) -> Result<GoHeader<'_>, ReadFault> {
    let mut reader = reader(source);
    reader.read_keyword(b"package");
    reader.read_ident();
    reader.read_imports();
    let syntax = reader.fault == Some(ReadFault::Syntax);
    let text = if syntax {
        reader.source
    } else {
        reader.taken()?
    };
    Ok(GoHeader {
        text,
        nul_follows: syntax && reader.rest().contains(&0),
        strings: reader.strings,
    })
}
