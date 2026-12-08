//! Finding the comments of a file, and the note text inside a comment.

use std::borrow::Cow;

use gomodfile::{File, FileSyntax, ParseErrors, WorkFile};
use gosyntax::scanner::{Error, Lexeme, Mode, Scanner, strip_carriage_returns};
use gosyntax::token::Token;

use crate::fault::ParseError;

/// A comment: where it starts in the file, and its text from the `//` or
/// `/*` on, as Go's scanners give it.
#[derive(Debug)]
pub struct Comment<'src> {
    /// The offset of the first byte.
    pub start: usize,
    /// The text.
    pub text: Cow<'src, [u8]>,
}

/// The note text of a comment.
#[derive(Debug)]
pub struct Adjusted<'text> {
    /// What follows the `@`.
    pub text: &'text [u8],
    /// What Go adds to the start of the comment to place its notes: the
    /// offset of the `@`.
    pub offset: usize,
}

/// The comments of a file that may hold notes, by the extension of its
/// name.
pub fn comments<'src>(
    filename: &str,
    content: &'src [u8],
) -> Result<Vec<Comment<'src>>, ParseError> {
    match extension(filename) {
        "s" => Ok(scan(content)),
        "go" if has_package_clause(content) => Ok(scan(content)),
        "mod" => File::parse(filename, content)
            .map(|file| statement_comments(&file.syntax))
            .map_err(|errors| rejected(&errors)),
        "work" => WorkFile::parse(filename, content)
            .map(|file| statement_comments(&file.syntax))
            .map_err(|errors| rejected(&errors)),
        _ => Ok(Vec::new()),
    }
}

/// What follows the last `.` of the last element of `filename`, as Go's
/// `filepath.Ext` without the dot.
fn extension(filename: &str) -> &str {
    let base = filename.rsplit('/').next().unwrap_or(filename);
    base.rsplit_once('.').map_or("", |(_, extension)| extension)
}

/// Every comment of Go source or of assembly, which Go scans as Go.
fn scan(content: &[u8]) -> Vec<Comment<'_>> {
    let mut scanner = Scanner::new(content, Mode::ScanComments);
    let mut found = Vec::new();
    loop {
        let lexeme = scanner.scan();
        if lexeme.token == Token::Eof {
            return found;
        }
        if lexeme.token == Token::Comment {
            found.push(Comment {
                start: widen(lexeme.pos),
                text: strip_carriage_returns(scanner.text(lexeme)),
            });
        }
    }
}

/// Whether Go's parser keeps the comments of this source.
///
/// Go reads the notes of a `.go` file from the syntax tree, and the parser
/// returns an empty tree, with no comments, when the package clause is
/// wrong or when the scanner met an error before the token after it.
fn has_package_clause(content: &[u8]) -> bool {
    let mut scanner = Scanner::new(content, Mode::SkipComments);
    let clause = [scanner.scan(), scanner.scan(), scanner.scan()];
    let [package, name, end] = clause.map(|lexeme| lexeme.token);
    if package != Token::Package || name != Token::Ident {
        return false;
    }
    // The parser looks one token past a semicolon, and stays on a closing
    // bracket, which it takes for the end of the clause.
    let seen = if end == Token::Semicolon {
        scanner.scan()
    } else if matches!(end, Token::Rparen | Token::Rbrace) {
        clause[2]
    } else {
        return false;
    };
    if seen.token == Token::Eof {
        return scanner.errors().is_empty();
    }
    !scanner.errors().iter().any(|error| met_by(seen, error))
}

/// Whether the scanner had reported `error` once it had read `lexeme`.
///
/// Go's scanner reads one character past a token, and reports a character
/// it cannot read at once, before the token that holds it.
fn met_by(lexeme: Lexeme, error: &Error) -> bool {
    const UNREADABLE: [&str; 3] = [
        "illegal character NUL",
        "illegal UTF-8 encoding",
        "illegal byte order mark",
    ];
    let unreadable = UNREADABLE
        .iter()
        .any(|message| error.message.starts_with(message));
    error.pos < lexeme.end || error.pos == lexeme.end && unreadable
}

/// The comments before and after each top-level statement of a `go.mod` or
/// `go.work` file. Go does not look inside a block.
fn statement_comments(syntax: &FileSyntax) -> Vec<Comment<'static>> {
    let mut found = Vec::new();
    for statement in syntax.stmts() {
        let comments = statement.comments();
        let before = syntax.comments(comments.before);
        for comment in before.iter().chain(syntax.comments(comments.suffix)) {
            found.push(Comment {
                start: comment.start.byte(),
                text: Cow::Owned(syntax.text(comment.token).to_vec()),
            });
        }
    }
    found
}

/// The error for a `go.mod` or `go.work` file that Go does not accept.
fn rejected(errors: &ParseErrors) -> ParseError {
    ParseError {
        offset: None,
        message: errors.to_string().into(),
    }
}

/// The note text of the comment `text`, if it has one: a comment whose
/// first character is `@`, or one that holds `//@` further in, so that a
/// note can sit inside another comment.
pub fn adjusted_note(text: &[u8]) -> Option<Adjusted<'_>> {
    let text = if text.starts_with(b"/*") {
        text.strip_suffix(b"*/").unwrap_or(text)
    } else {
        text
    };
    let text = text.get(2..)?;
    let at = text.iter().position(|&byte| byte == b'@')?;
    let nested = at > 2 && text.get(at - 2..at) == Some(b"//");
    if at != 0 && !nested {
        return None;
    }
    Some(Adjusted {
        text: text.get(at + 1..)?,
        offset: at + 2,
    })
}

/// A scanner offset as an index.
fn widen(offset: u32) -> usize {
    usize::try_from(offset).unwrap_or(usize::MAX)
}
