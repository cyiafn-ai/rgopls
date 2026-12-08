//! The lexer: bytes to tokens, as `readToken` of Go's `modfile/read.go`.

use gosyntax::literal;

use crate::fault::ParseError;
use crate::tree::{Comment, Pos, Position, Text};

const BLOCK_COMMENT: &str = "mod files must use // comments (not /* */ comments)";
const EOF_IN_STRING: &str = "unexpected EOF in string";

/// What a token is, as far as the parser cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The end of the file.
    Eof,
    /// A comment after a token on its line, with its line ending.
    EolComment,
    /// A comment on a line of its own, with its line ending.
    Comment,
    /// A line feed.
    Newline,
    /// `(`
    Open,
    /// `)`
    Close,
    /// An identifier, a quoted string, or one of `[ ] { } ,`.
    Word,
}

impl Kind {
    /// Whether the token ends a line.
    pub const fn is_eol(self) -> bool {
        matches!(self, Self::Eof | Self::EolComment | Self::Newline)
    }
}

/// One token.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    /// The byte where the token starts.
    pub start: usize,
    /// The byte where it ends. For a comment that is after its line
    /// ending.
    pub end: usize,
    /// Its bytes. A comment's leave out the line ending.
    pub text: Text,
}

/// How many bytes the character at the start of `rest` takes, if it can
/// be part of an identifier: any printable character except the space
/// and the punctuation that is a token of its own. A byte that is not
/// UTF-8 is U+FFFD to Go, which is printable.
fn ident_len(rest: &[u8]) -> Option<usize> {
    let &first = rest.first()?;
    if first.is_ascii() {
        let punctuation = matches!(first, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',');
        return (first.is_ascii_graphic() && !punctuation).then_some(1);
    }
    let (ch, size) = gounicode::decode_first(rest)?;
    gounicode::is_print(ch).then_some(size)
}

/// The lexer. It always holds the next token, so its place, which an
/// error reports, is one token ahead of the parser.
pub struct Lexer<'a> {
    name: &'a str,
    input: &'a [u8],
    /// The byte of the input that is read next.
    at: usize,
    token: Token,
    /// The end-of-line comments seen so far, for the parser to hand to the
    /// nodes they follow.
    comments: Vec<Comment>,
}

impl<'a> Lexer<'a> {
    /// A lexer over `input` that has read the first token.
    pub fn new(name: &'a str, input: &'a [u8]) -> Result<Self, ParseError> {
        let token = Token {
            kind: Kind::Eof,
            start: 0,
            end: 0,
            text: Text::default(),
        };
        let mut lexer = Self {
            name,
            input,
            at: 0,
            token,
            comments: Vec::new(),
        };
        lexer.read_token()?;
        Ok(lexer)
    }

    /// The name of the file, for messages.
    pub const fn name(&self) -> &'a str {
        self.name
    }

    /// The kind of the token that [`lex`](Self::lex) returns next.
    pub const fn peek(&self) -> Kind {
        self.token.kind
    }

    /// The next token.
    pub fn lex(&mut self) -> Result<Token, ParseError> {
        let token = self.token;
        self.read_token()?;
        Ok(token)
    }

    /// The end-of-line comments of the whole file, once it is read.
    pub fn into_comments(self) -> Vec<Comment> {
        self.comments
    }

    /// The line, character and byte of the byte `at` of the input.
    pub fn position(&self, at: usize) -> Position {
        Position::of(self.input, at)
    }

    /// An error where the lexer is.
    pub fn fail<T>(&self, message: &str) -> Result<T, ParseError> {
        self.fail_at(self.at, message)
    }

    /// An error at the byte `at`.
    fn fail_at<T>(&self, at: usize, message: &str) -> Result<T, ParseError> {
        Err(ParseError {
            filename: self.name.into(),
            pos: self.position(at),
            message: message.into(),
        })
    }

    /// The input that is not read yet.
    fn rest(&self) -> &'a [u8] {
        self.input.get(self.at..).unwrap_or_default()
    }

    /// Reads the next token into `self.token`.
    fn read_token(&mut self) -> Result<(), ParseError> {
        let spaces = self.rest().iter();
        self.at += spaces
            .take_while(|&&byte| matches!(byte, b' ' | b'\t' | b'\r'))
            .count();
        if self.rest().starts_with(b"//") {
            self.comment();
            return Ok(());
        }
        if self.rest().starts_with(b"/*") {
            return self.fail(BLOCK_COMMENT);
        }
        let start = self.at;
        let kind = match self.rest().first() {
            None => Kind::Eof,
            Some(b'\n') => self.punctuation(Kind::Newline),
            Some(b'(') => self.punctuation(Kind::Open),
            Some(b')') => self.punctuation(Kind::Close),
            Some(b'[' | b']' | b'{' | b'}' | b',') => self.punctuation(Kind::Word),
            Some(&quote @ (b'"' | b'`')) => self.string(quote)?,
            Some(_) => self.ident()?,
        };
        self.token = Token {
            kind,
            start,
            end: self.at,
            text: Text::new(start, self.at),
        };
        Ok(())
    }

    /// Reads a token of one byte.
    const fn punctuation(&mut self, kind: Kind) -> Kind {
        self.at += 1;
        kind
    }

    /// Reads a comment to the end of its line. A comment with a token
    /// before it on the line is also kept for the nodes of the tree.
    fn comment(&mut self) {
        let start = self.at;
        let before = self.input.get(..start).unwrap_or_default();
        let mut line = before.iter().rev().take_while(|&&byte| byte != b'\n');
        let suffix = line.any(|&byte| !matches!(byte, b' ' | b'\t' | b'\r'));
        let rest = self.rest();
        let ending = rest.iter().position(|&byte| byte == b'\n');
        let (whole, end) = ending.map_or((rest, self.input.len()), |index| {
            (rest.get(..index).unwrap_or_default(), start + index + 1)
        });
        let body = whole.strip_suffix(b"\r").filter(|_| ending.is_some());
        let text = Text::new(start, start + body.unwrap_or(whole).len());
        self.at = end;
        let kind = if suffix {
            Kind::EolComment
        } else {
            Kind::Comment
        };
        self.token = Token {
            kind,
            start,
            end,
            text,
        };
        if suffix {
            let comment = Comment {
                start: Pos::at(start),
                token: text,
                suffix,
            };
            self.comments.push(comment);
        }
    }

    /// Reads a string in `"` or backquotes. It may not hold a line feed,
    /// except after a backslash in a `"` string.
    fn string(&mut self, quote: u8) -> Result<Kind, ParseError> {
        let start = self.at;
        self.at += 1;
        loop {
            let byte = match self.rest().first() {
                None => return self.fail_at(start, EOF_IN_STRING),
                Some(b'\n') => return self.fail("unexpected newline in string"),
                Some(&byte) => byte,
            };
            self.at += 1;
            if byte == quote {
                return Ok(Kind::Word);
            }
            let escape = byte == b'\\' && quote != b'`';
            if escape && self.rest().is_empty() {
                return self.fail_at(start, EOF_IN_STRING);
            }
            self.at += usize::from(escape);
        }
    }

    /// Reads an identifier, which ends before a comment.
    fn ident(&mut self) -> Result<Kind, ParseError> {
        if ident_len(self.rest()).is_none() {
            let odd = gounicode::decode_first(self.rest()).map_or('\0', |(ch, _)| ch);
            let quoted = literal::quote_rune(odd);
            return self.fail(&format!("unexpected input character {quoted}"));
        }
        while let Some(size) = ident_len(self.rest()) {
            if self.rest().starts_with(b"//") {
                break;
            }
            if self.rest().starts_with(b"/*") {
                return self.fail(BLOCK_COMMENT);
            }
            self.at += size;
        }
        Ok(Kind::Word)
    }
}
