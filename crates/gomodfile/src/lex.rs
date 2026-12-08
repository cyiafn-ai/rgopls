//! The lexer: bytes to tokens, as `readToken` of Go's `modfile/read.go`.

use gosyntax::literal;

use crate::fault::ParseError;
use crate::tree::{Comment, Position, Text};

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
    /// Where the token starts.
    pub pos: Position,
    /// Where it ends. For a comment that is after its line ending.
    pub end: Position,
    /// Its bytes. A comment's leave out the line ending.
    pub text: Text,
}

/// Whether `ch` can be part of an identifier: any printable character
/// except the space and the punctuation that is a token of its own.
fn is_ident(ch: char) -> bool {
    !matches!(ch, ' ' | '(' | ')' | '[' | ']' | '{' | '}' | ',') && gounicode::is_print(ch)
}

/// The lexer. It always holds the next token, so its position, which an
/// error reports, is one token ahead of the parser.
pub struct Lexer<'a> {
    name: &'a str,
    input: &'a [u8],
    pos: Position,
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
            pos: Position::START,
            end: Position::START,
            text: Text::default(),
        };
        let mut lexer = Self {
            name,
            input,
            pos: Position::START,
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

    /// An error at the lexer's position.
    pub fn fail<T>(&self, message: &str) -> Result<T, ParseError> {
        Err(ParseError {
            filename: self.name.into(),
            pos: self.pos,
            message: message.into(),
        })
    }

    /// The input that is not read yet.
    fn rest(&self) -> &'a [u8] {
        self.input.get(self.pos.byte..).unwrap_or_default()
    }

    /// The next character and its length. A byte that is not UTF-8 is
    /// U+FFFD, which is printable, so it can be part of an identifier.
    fn peek_rune(&self) -> Option<(char, usize)> {
        let rest = self.rest();
        match rest.first() {
            Some(&byte) if byte.is_ascii() => Some((char::from(byte), 1)),
            _ => gounicode::decode_first(rest),
        }
    }

    /// Reads one character.
    fn read_rune(&mut self) -> Option<char> {
        let (ch, size) = self.peek_rune()?;
        self.pos.byte += size;
        if ch == '\n' {
            self.pos.line += 1;
            self.pos.rune = 1;
        } else {
            self.pos.rune += 1;
        }
        Some(ch)
    }

    /// Makes the token that started at `start` and ends here.
    const fn finish(&mut self, kind: Kind, start: Position) {
        let text = Text {
            start: start.byte,
            end: self.pos.byte,
        };
        self.token = Token {
            kind,
            pos: start,
            end: self.pos,
            text,
        };
    }

    /// Reads the next token into `self.token`.
    fn read_token(&mut self) -> Result<(), ParseError> {
        while let Some(&byte) = self.rest().first() {
            if matches!(byte, b' ' | b'\t' | b'\r') {
                self.read_rune();
            } else if self.rest().starts_with(b"//") {
                self.comment();
                return Ok(());
            } else if self.rest().starts_with(b"/*") {
                return self.fail(BLOCK_COMMENT);
            } else {
                break;
            }
        }
        let start = self.pos;
        let kind = match self.rest().first() {
            None => Kind::Eof,
            Some(b'\n') => self.punctuation(Kind::Newline),
            Some(b'(') => self.punctuation(Kind::Open),
            Some(b')') => self.punctuation(Kind::Close),
            Some(b'[' | b']' | b'{' | b'}' | b',') => self.punctuation(Kind::Word),
            Some(&quote @ (b'"' | b'`')) => self.string(start, char::from(quote))?,
            Some(_) => self.ident()?,
        };
        self.finish(kind, start);
        Ok(())
    }

    /// Reads a token of one character.
    fn punctuation(&mut self, kind: Kind) -> Kind {
        self.read_rune();
        kind
    }

    /// Reads a comment to the end of its line. A comment with a token
    /// before it on the line is also kept for the nodes of the tree.
    fn comment(&mut self) {
        let start = self.pos;
        let before = self.input.get(..start.byte).unwrap_or_default();
        let mut line = before.iter().rev().take_while(|&&byte| byte != b'\n');
        let suffix = line.any(|&byte| !matches!(byte, b' ' | b'\t' | b'\r'));
        while self.read_rune().is_some_and(|ch| ch != '\n') {}
        let whole = self
            .input
            .get(start.byte..self.pos.byte)
            .unwrap_or_default();
        let ending = if whole.ends_with(b"\r\n") {
            2
        } else {
            usize::from(whole.ends_with(b"\n"))
        };
        let text = Text {
            start: start.byte,
            end: self.pos.byte - ending,
        };
        let kind = if suffix {
            Kind::EolComment
        } else {
            Kind::Comment
        };
        self.token = Token {
            kind,
            pos: start,
            end: self.pos,
            text,
        };
        if suffix {
            let comment = Comment {
                start,
                token: text,
                suffix,
            };
            self.comments.push(comment);
        }
    }

    /// Reads a string in `"` or backquotes. It may not hold a line feed,
    /// except after a backslash in a `"` string.
    fn string(&mut self, start: Position, quote: char) -> Result<Kind, ParseError> {
        self.read_rune();
        loop {
            match self.rest().first() {
                None => return self.fail_at(start, EOF_IN_STRING),
                Some(b'\n') => return self.fail("unexpected newline in string"),
                Some(_) => {}
            }
            let ch = self.read_rune();
            if ch == Some(quote) {
                return Ok(Kind::Word);
            }
            if ch == Some('\\') && quote != '`' && self.read_rune().is_none() {
                return self.fail_at(start, EOF_IN_STRING);
            }
        }
    }

    /// An error at `pos`, where the lexer stays.
    fn fail_at<T>(&mut self, pos: Position, message: &str) -> Result<T, ParseError> {
        self.pos = pos;
        self.fail(message)
    }

    /// Reads an identifier, which ends before a comment.
    fn ident(&mut self) -> Result<Kind, ParseError> {
        if let Some((ch, _)) = self.peek_rune()
            && !is_ident(ch)
        {
            let quoted = literal::quote_rune(ch);
            return self.fail(&format!("unexpected input character {quoted}"));
        }
        while self.peek_rune().is_some_and(|(ch, _)| is_ident(ch)) {
            if self.rest().starts_with(b"//") {
                break;
            }
            if self.rest().starts_with(b"/*") {
                return self.fail(BLOCK_COMMENT);
            }
            self.read_rune();
        }
        Ok(Kind::Word)
    }
}
