//! The tokens of a note comment, as Go's `text/scanner` gives them in its
//! `GoTokens` mode with newlines kept.
//!
//! The Go scanner of `gosyntax` does the reading. This module turns its
//! view into the one the note grammar is written against: a newline is a
//! token wherever it is, keywords are plain names, and an operator is one
//! character.

use gosyntax::scanner::{Lexeme, Mode, Scanner};
use gosyntax::token::Token as GoToken;

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The end of the comment.
    Eof,
    /// One or more line ends.
    Newline,
    /// A name. Go keywords are names here.
    Ident,
    /// An integer literal.
    Int,
    /// A floating-point literal.
    Float,
    /// A rune literal.
    Char,
    /// A string literal, quoted or raw.
    Str,
    /// `(`.
    Open,
    /// `)`.
    Close,
    /// `,`.
    Comma,
    /// `=`.
    Equals,
    /// `-`.
    Minus,
    /// Anything else, which no note may hold.
    Other,
}

/// A token and the bytes of the comment it spans.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    /// What it is.
    pub kind: Kind,
    /// The offset of its first byte.
    pub start: usize,
    /// The offset after its last byte.
    pub end: usize,
}

/// The tokens of one comment, with one token of lookahead and the first
/// error, after which the comment reads as ended.
#[derive(Debug)]
pub struct Tokens<'text> {
    text: &'text [u8],
    scanner: Scanner<'text>,
    /// The token [`Self::peek`] last returned and nothing took yet.
    current: Option<Token>,
    /// The token after a newline that was reported first.
    held: Option<Token>,
    /// Where the last lexeme ended.
    gap_start: usize,
    fault: Option<String>,
}

impl<'text> Tokens<'text> {
    /// The tokens of `text`.
    pub fn new(text: &'text [u8]) -> Self {
        Self {
            text,
            scanner: Scanner::new(text, Mode::ScanComments),
            current: None,
            held: None,
            gap_start: 0,
            fault: None,
        }
    }

    /// The next token, which stays the next one until [`Self::take`].
    pub fn peek(&mut self) -> Token {
        if self.fault.is_some() {
            let end = self.text.len();
            return Token {
                kind: Kind::Eof,
                start: end,
                end,
            };
        }
        if let Some(token) = self.current {
            return token;
        }
        let token = self.held.take().unwrap_or_else(|| self.scan());
        self.current = Some(token);
        token
    }

    /// What the next token is.
    pub fn kind(&mut self) -> Kind {
        self.peek().kind
    }

    /// Takes the next token and returns its text.
    pub fn take(&mut self) -> &'text [u8] {
        let token = self.peek();
        self.current = None;
        self.text.get(token.start..token.end).unwrap_or_default()
    }

    /// Takes the line ends that come next.
    pub fn skip_newlines(&mut self) {
        while self.kind() == Kind::Newline {
            self.take();
        }
    }

    /// Records `message` as the error, unless there is one already.
    pub fn fail(&mut self, message: String) {
        self.fault.get_or_insert(message);
    }

    /// The error of the comment: the first one recorded, or else the first
    /// one of the scanner.
    pub fn into_fault(self) -> Option<String> {
        let scanned = self.scanner.errors().first();
        self.fault
            .or_else(|| scanned.map(|error| error.message.clone()))
    }

    /// How Go's `scanner.TokenString` names the next token.
    pub fn describe(&mut self) -> String {
        let token = self.peek();
        let name = match token.kind {
            Kind::Eof => "EOF",
            Kind::Newline => "\"\\n\"",
            Kind::Ident => "Ident",
            Kind::Int => "Int",
            Kind::Float => "Float",
            Kind::Char => "Char",
            Kind::Str => "String",
            Kind::Open | Kind::Close | Kind::Comma | Kind::Equals | Kind::Minus | Kind::Other => {
                let text = self.text.get(token.start..token.end).unwrap_or_default();
                return gosyntax::literal::quote_bytes(text);
            }
        };
        name.to_owned()
    }

    /// Reads one token from the scanner. A line end between two lexemes is
    /// reported first, and the lexeme after it is held for the next call.
    fn scan(&mut self) -> Token {
        let mut newline = None;
        loop {
            let lexeme = self.scanner.scan();
            if lexeme.token == GoToken::Semicolon && lexeme.pos == lexeme.end {
                // Go's scanner ends a statement here. A note has no
                // statements, and the gap below shows the line end itself.
                continue;
            }
            let (start, end) = span(lexeme);
            let gap = self.text.get(self.gap_start..start).unwrap_or_default();
            if let Some(at) = gap.iter().position(|&byte| byte == b'\n') {
                newline.get_or_insert(self.gap_start + at);
            }
            self.gap_start = end;
            if lexeme.token == GoToken::Comment {
                continue;
            }
            let kind = classify(lexeme.token);
            let token = Token { kind, start, end };
            let Some(at) = newline else {
                return token;
            };
            self.held = Some(token);
            return Token {
                kind: Kind::Newline,
                start: at,
                end: at + 1,
            };
        }
    }
}

/// The bytes a lexeme spans.
fn span(lexeme: Lexeme) -> (usize, usize) {
    let widen = |offset: u32| usize::try_from(offset).unwrap_or(usize::MAX);
    (widen(lexeme.pos), widen(lexeme.end))
}

/// The kind of a Go token, as the note grammar sees it.
fn classify(token: GoToken) -> Kind {
    if token.is_keyword() {
        return Kind::Ident;
    }
    if token == GoToken::Eof {
        Kind::Eof
    } else if token == GoToken::Ident {
        Kind::Ident
    } else if token == GoToken::Int {
        Kind::Int
    } else if token == GoToken::Float {
        Kind::Float
    } else if token == GoToken::Char {
        Kind::Char
    } else if token == GoToken::String {
        Kind::Str
    } else {
        punctuation(token)
    }
}

/// The kind of an operator token.
fn punctuation(token: GoToken) -> Kind {
    if token == GoToken::Lparen {
        Kind::Open
    } else if token == GoToken::Rparen {
        Kind::Close
    } else if token == GoToken::Comma {
        Kind::Comma
    } else if token == GoToken::Assign {
        Kind::Equals
    } else if token == GoToken::Sub {
        Kind::Minus
    } else {
        Kind::Other
    }
}
