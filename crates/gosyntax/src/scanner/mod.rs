//! The Go scanner: a port of `go/scanner` that turns source bytes into
//! [`Lexeme`]s, token for token and error for error.
//!
//! A lexeme is a token and a byte range, never a copy of the text, so
//! scanning valid source allocates only the line-start table.

mod classes;
mod comment;
mod cursor;
mod lines;
mod number;
mod quoted;
#[cfg(test)]
mod tests;

pub use comment::{LineDirective, Span, literal_text, strip_carriage_returns};
use cursor::{BYTE_ORDER_MARK, Cursor, position};
pub use lines::{Adjusted, LineColumn, adjusted, adjusted_error, line_column};

use crate::token::{self, Token};

/// What [`Scanner::scan`] does with comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Comments are skipped. They still end a line for semicolon insertion.
    SkipComments,
    /// Comments are returned as [`Token::Comment`] lexemes.
    ScanComments,
}

/// A token and where it is in the source, as byte offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lexeme {
    /// The offset of the first byte.
    pub pos: u32,
    /// The kind of token.
    pub token: Token,
    /// The offset just after the last byte. A semicolon that the scanner
    /// inserted at a newline or at the end of the source is empty: its `end`
    /// equals its `pos`.
    pub end: u32,
}

/// A syntax error: where it is, and `go/scanner`'s message for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The byte offset the message is about.
    pub pos: u32,
    /// The message, worded exactly as `go/scanner` words it.
    pub message: String,
}

/// What a scanner has learned about a file, apart from its tokens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// The offset of each line start, in order. The first is 0.
    pub lines: Vec<u32>,
    /// The errors, in the order `go/scanner` reports them.
    pub errors: Vec<Error>,
    /// The `//line` and `/*line*/` directives, in source order.
    pub directives: Vec<LineDirective>,
}

/// Scans Go source one token at a time.
#[derive(Debug)]
pub struct Scanner<'src> {
    cursor: Cursor<'src>,
    mode: Mode,
    /// Whether a newline or the end of the source now ends a statement.
    insert_semicolon: bool,
    /// The first newline inside the comment just scanned, when that newline
    /// ends a statement: the next lexeme is a semicolon there.
    comment_newline: Option<u32>,
    directives: Vec<LineDirective>,
}

impl<'src> Scanner<'src> {
    /// A scanner at the start of `src`. A byte order mark there is skipped.
    ///
    /// Offsets are `u32`, so bytes past the first 4 GiB are not scanned.
    #[must_use]
    pub fn new(src: &'src [u8], mode: Mode) -> Self {
        Self {
            cursor: Cursor::new(src),
            mode,
            insert_semicolon: false,
            comment_newline: None,
            directives: Vec::new(),
        }
    }

    /// The next token. At the end of the source every call returns
    /// [`Token::Eof`].
    ///
    /// Scanning never fails: an error is recorded in [`Self::errors`] and the
    /// scanner still returns the most plausible token.
    pub fn scan(&mut self) -> Lexeme {
        loop {
            if let Some(lexeme) = self.scan_once() {
                return lexeme;
            }
        }
    }

    /// The source text of `lexeme`. It is empty for an inserted semicolon
    /// and for the end of the source.
    #[must_use]
    pub fn text(&self, lexeme: Lexeme) -> &'src [u8] {
        let span = Span {
            start: lexeme.pos,
            end: lexeme.end,
        };
        span.text(self.cursor.source())
    }

    /// The errors found so far, in the order `go/scanner` reports them to
    /// its error handler. That is not always the order of their positions.
    #[must_use]
    pub fn errors(&self) -> &[Error] {
        self.cursor.errors()
    }

    /// Where `go/scanner` reported `error`, one of [`Self::errors`]: see
    /// [`adjusted_error`].
    #[must_use]
    pub fn error_place(&self, error: &Error) -> Adjusted {
        adjusted_error(
            self.cursor.source(),
            self.cursor.lines(),
            &self.directives,
            error,
        )
    }

    /// The offset of each line start read so far. The first is 0.
    #[must_use]
    pub fn lines(&self) -> &[u32] {
        self.cursor.lines()
    }

    /// The `//line` and `/*line*/` directives read so far, in source order.
    #[must_use]
    pub fn directives(&self) -> &[LineDirective] {
        &self.directives
    }

    /// The tables built while scanning.
    #[must_use]
    pub fn into_parts(self) -> Parts {
        let (lines, errors) = self.cursor.into_tables();
        let directives = self.directives;
        Parts {
            lines,
            errors,
            directives,
        }
    }

    /// Scans one token, or skips one comment and returns `None`.
    fn scan_once(&mut self) -> Option<Lexeme> {
        if let Some(pos) = self.comment_newline.take() {
            return Some(inserted_semicolon(pos));
        }
        self.skip_whitespace();
        let start = self.cursor.offset();
        let token = match self.cursor.ch() {
            None if self.insert_semicolon => return Some(self.end_statement(start)),
            None => Token::Eof,
            Some('\n') => {
                // Whitespace ends at a newline only when it ends a statement.
                self.cursor.next();
                return Some(self.end_statement(start));
            }
            Some(ch) if is_letter(ch) => self.identifier(start),
            Some(ch) if self.starts_number(ch) => number::scan(&mut self.cursor),
            Some(ch) => {
                self.cursor.next();
                self.symbol(start, ch)
            }
        };
        // A comment and an illegal character leave the statement open or
        // closed as it was.
        if token != Token::Comment && token != Token::Illegal {
            self.insert_semicolon = ends_statement(token);
        }
        let returned = token != Token::Comment || self.mode == Mode::ScanComments;
        returned.then(|| Lexeme {
            pos: position(start),
            token,
            end: position(self.cursor.offset()),
        })
    }

    /// Moves to the next character that is not white space. A newline is
    /// white space unless it ends a statement.
    fn skip_whitespace(&mut self) {
        while match self.cursor.ch() {
            Some(' ' | '\t' | '\r') => true,
            Some('\n') => !self.insert_semicolon,
            Some(_) | None => false,
        } {
            self.cursor.next();
        }
    }

    /// The semicolon inserted at `offset`, where a statement ends.
    fn end_statement(&mut self, offset: usize) -> Lexeme {
        self.insert_semicolon = false;
        inserted_semicolon(position(offset))
    }

    /// Whether a number starts at the current character `ch`.
    fn starts_number(&self, ch: char) -> bool {
        ch.is_ascii_digit() || (ch == '.' && self.cursor.peek().is_ascii_digit())
    }

    /// Scans the identifier or keyword that starts at `start`.
    fn identifier(&mut self, start: usize) -> Token {
        loop {
            self.cursor.skip_while(classes::IDENTIFIER);
            let more = self
                .cursor
                .ch()
                .is_some_and(|ch| !ch.is_ascii() && (is_letter(ch) || gounicode::is_digit(ch)));
            if !more {
                return token::lookup(self.cursor.text_from(start));
            }
        }
    }

    /// Scans the token that starts at `start` with `ch`, which is already
    /// consumed and starts neither an identifier nor a number.
    fn symbol(&mut self, start: usize, ch: char) -> Token {
        match ch {
            '"' => quoted::string(&mut self.cursor, start),
            '\'' => quoted::rune(&mut self.cursor, start),
            '`' => quoted::raw_string(&mut self.cursor, start),
            '/' if matches!(self.cursor.ch(), Some('/' | '*')) => self.comment(start),
            _ => self.operator(ch).unwrap_or_else(|| self.illegal(start, ch)),
        }
    }

    /// Scans the comment that starts at `start`, whose first `/` is consumed.
    fn comment(&mut self, start: usize) -> Token {
        let file = self.directives.last().and_then(|last| last.file);
        let comment = comment::scan(&mut self.cursor, start, file);
        self.directives.extend(comment.directive);
        if self.insert_semicolon && comment.newline.is_some() {
            self.comment_newline = comment.newline;
            self.insert_semicolon = false;
        }
        Token::Comment
    }

    /// The operator or delimiter that starts with the consumed character
    /// `ch`, or `None` when no token starts with it.
    fn operator(&mut self, ch: char) -> Option<Token> {
        use Token as T;
        let token = match ch {
            ':' => self.longest(T::Colon, &[('=', T::Define)]),
            '.' => self.period(),
            ',' => T::Comma,
            ';' => T::Semicolon,
            '(' => T::Lparen,
            ')' => T::Rparen,
            '[' => T::Lbrack,
            ']' => T::Rbrack,
            '{' => T::Lbrace,
            '}' => T::Rbrace,
            '+' => self.longest(T::Add, &[('=', T::AddAssign), ('+', T::Inc)]),
            '-' => self.longest(T::Sub, &[('=', T::SubAssign), ('-', T::Dec)]),
            '*' => self.longest(T::Mul, &[('=', T::MulAssign)]),
            '/' => self.longest(T::Quo, &[('=', T::QuoAssign)]),
            '%' => self.longest(T::Rem, &[('=', T::RemAssign)]),
            '^' => self.longest(T::Xor, &[('=', T::XorAssign)]),
            '<' => {
                let shorter = [('-', T::Arrow), ('=', T::Leq), ('<', T::Shl)];
                self.longest_assign(T::Lss, &shorter, T::Shl, T::ShlAssign)
            }
            '>' => {
                let shorter = [('=', T::Geq), ('>', T::Shr)];
                self.longest_assign(T::Gtr, &shorter, T::Shr, T::ShrAssign)
            }
            '=' => self.longest(T::Assign, &[('=', T::Eql)]),
            '!' => self.longest(T::Not, &[('=', T::Neq)]),
            '&' => {
                let shorter = [('^', T::AndNot), ('=', T::AndAssign), ('&', T::Land)];
                self.longest_assign(T::And, &shorter, T::AndNot, T::AndNotAssign)
            }
            '|' => self.longest(T::Or, &[('=', T::OrAssign), ('|', T::Lor)]),
            '~' => T::Tilde,
            _ => return None,
        };
        Some(token)
    }

    /// `single`, or the two-character token of the entry in `longer` whose
    /// character is the current one, which is then consumed.
    fn longest(&mut self, single: Token, longer: &[(char, Token)]) -> Token {
        let ch = self.cursor.ch();
        let found = longer.iter().find(|&&(second, _)| ch == Some(second));
        found.map_or(single, |&(_, token)| {
            self.cursor.next();
            token
        })
    }

    /// As [`Self::longest`], then `assign` when the token is `operator` and
    /// an `=` follows it.
    fn longest_assign(
        &mut self,
        single: Token,
        longer: &[(char, Token)],
        operator: Token,
        assign: Token,
    ) -> Token {
        let token = self.longest(single, longer);
        if token == operator {
            self.longest(operator, &[('=', assign)])
        } else {
            token
        }
    }

    /// The token after a consumed `.`: an ellipsis when two more follow.
    fn period(&mut self) -> Token {
        if self.cursor.ch() == Some('.') && self.cursor.peek() == b'.' {
            self.cursor.next();
            self.cursor.next();
            Token::Ellipsis
        } else {
            Token::Period
        }
    }

    /// Reports the consumed character `ch` at `start`, which starts no token.
    fn illegal(&mut self, start: usize, ch: char) -> Token {
        // The cursor has already reported a misplaced byte order mark.
        if ch == '“' || ch == '”' {
            let message = format!("curly quotation mark '{ch}' (use neutral '\"')");
            self.cursor.error(start, message);
        } else if ch != BYTE_ORDER_MARK {
            let message = format!("illegal character {}", unicode_notation(ch));
            self.cursor.error(start, message);
        }
        Token::Illegal
    }
}

/// The empty semicolon lexeme at `pos`.
const fn inserted_semicolon(pos: u32) -> Lexeme {
    Lexeme {
        pos,
        token: Token::Semicolon,
        end: pos,
    }
}

/// Whether a newline after `token` ends a statement, by the semicolon rule
/// of the Go specification.
fn ends_statement(token: Token) -> bool {
    token.is_literal()
        || matches!(
            token,
            Token::Break
                | Token::Continue
                | Token::Fallthrough
                | Token::Return
                | Token::Inc
                | Token::Dec
                | Token::Rparen
                | Token::Rbrack
                | Token::Rbrace
        )
}

/// Whether `ch` can start an identifier.
fn is_letter(ch: char) -> bool {
    if ch.is_ascii() {
        classes::is(Some(ch), classes::LETTER)
    } else {
        gounicode::is_letter(ch)
    }
}

/// `ch` as Go's `%#U` prints it: `U+0040 '@'`, or the code point alone when
/// the character is not printable.
#[must_use]
pub fn unicode_notation(ch: char) -> String {
    let code = u32::from(ch);
    if gounicode::is_print(ch) {
        format!("U+{code:04X} '{ch}'")
    } else {
        format!("U+{code:04X}")
    }
}
