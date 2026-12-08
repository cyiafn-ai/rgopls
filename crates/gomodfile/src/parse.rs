//! The parser: tokens to the tree, as `parse` of Go's `modfile/read.go`.

use crate::fault::ParseError;
use crate::lex::{Kind, Lexer, Token};
use crate::tree::{
    Comment, CommentBlock, Comments, FileSyntax, Line, LineBlock, Paren, Pos, Position, Run, Stmt,
    Text, fits,
};

/// Parses a `go.mod` or `go.work` file into its syntax tree. `name` is
/// only for messages.
///
/// # Errors
///
/// The first thing that is not the syntax of such a file, with Go's
/// message and position. A file of 4 GiB or more is an error too, which
/// it is not in Go.
pub fn parse(name: &str, data: &[u8]) -> Result<FileSyntax, ParseError> {
    check_size(name, data.len())?;
    let mut parser = Parser {
        lexer: Lexer::new(name, data)?,
        tokens: Vec::new(),
        comments: Vec::new(),
    };
    let mut stmts = parser.file()?;
    let Parser {
        lexer,
        mut tokens,
        mut comments,
    } = parser;
    let eol = lexer.into_comments();
    let before = attach(&mut stmts, data, &eol, comments.len());
    comments.extend(eol);
    stmts.shrink_to_fit();
    tokens.shrink_to_fit();
    comments.shrink_to_fit();
    Ok(FileSyntax {
        name: name.to_owned(),
        before,
        stmts,
        bytes: data.to_vec(),
        tokens,
        comments,
    })
}

/// Refuses a file whose offsets the tree cannot hold: one of `len` bytes
/// or more than 4 GiB.
pub fn check_size(name: &str, len: usize) -> Result<(), ParseError> {
    if fits(len) {
        return Ok(());
    }
    let message = format!("file of {len} bytes is too large: the limit is 4 GiB");
    Err(ParseError::new(name, Position::default(), &message))
}

/// A whole-line comment as the tree keeps it.
fn whole_line(token: &Token) -> Comment {
    Comment {
        start: Pos::at(token.start),
        token: token.text,
        suffix: false,
    }
}

/// A line that is being read.
struct Partial {
    /// The byte where its first token starts.
    start: usize,
    /// The place of its first token in the list of tokens.
    run: usize,
    /// The byte where its last token ends. A `(` or `)` that is not the
    /// start or end of a block does not move it, as in Go, and nothing
    /// shows that: such a token is never the last of a line.
    end: usize,
}

/// The state of parsing one file: the lexer, and the two lists that the
/// nodes of the tree have runs of.
struct Parser<'a> {
    lexer: Lexer<'a>,
    /// The tokens of the lines read so far.
    tokens: Vec<Text>,
    /// The whole-line comments read so far, and the blank lines of blocks.
    comments: Vec<Comment>,
}

impl Parser<'_> {
    /// The run of tokens from the token `start` to the last one read.
    fn tokens_from(&self, start: usize) -> Run {
        Run::new(start, self.tokens.len() - start)
    }

    /// Starts a line with the next token.
    fn begin(&mut self) -> Result<Partial, ParseError> {
        let first = self.lexer.lex()?;
        let run = self.tokens.len();
        self.tokens.push(first.text);
        Ok(Partial {
            start: first.start,
            run,
            end: first.end,
        })
    }

    /// Adds a token to a line, which then ends where the token ends.
    fn extend(&mut self, line: &mut Partial, token: &Token) {
        self.tokens.push(token.text);
        line.end = token.end;
    }

    /// The line that `partial` has become.
    fn finish(&self, partial: &Partial, in_block: bool) -> Line {
        Line {
            comments: Comments::default(),
            start: Pos::at(partial.start),
            tokens: self.tokens_from(partial.run),
            in_block,
            end: Pos::at(partial.end),
        }
    }

    /// The run of comments from the comment `start` to the last one read.
    fn comments_from(&self, start: usize) -> Run {
        Run::new(start, self.comments.len() - start)
    }

    /// Parses the statements of a file. Comments directly before a
    /// statement go to it, and others make a statement of their own.
    fn file(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut stmts = Vec::new();
        // Where the comments that wait for a statement start: the byte of
        // the first one, and its place in the list.
        let mut pending: Option<(usize, usize)> = None;
        loop {
            let kind = self.lexer.peek();
            if kind == Kind::Comment {
                let token = self.lexer.lex()?;
                pending.get_or_insert((token.start, self.comments.len()));
                self.comments.push(whole_line(&token));
                continue;
            }
            let before = pending.take().map(|(byte, first)| CommentBlock {
                comments: Comments {
                    before: self.comments_from(first),
                    suffix: Run::default(),
                },
                start: Pos::at(byte),
            });
            match kind {
                Kind::Eof => {
                    stmts.extend(before.map(Stmt::Comments));
                    return Ok(stmts);
                }
                Kind::Newline => {
                    self.lexer.lex()?;
                    stmts.extend(before.map(Stmt::Comments));
                }
                Kind::Comment | Kind::EolComment | Kind::Open | Kind::Close | Kind::Word => {
                    let mut stmt = self.statement()?;
                    stmt.comments_mut().before =
                        before.map_or_else(Run::default, |block| block.comments.before);
                    stmts.push(stmt);
                }
            }
        }
    }

    /// Parses one top-level statement: a line, or a block when a `(`
    /// ends the line, alone or with a `)` after it. A `(` elsewhere is a
    /// token like any other.
    fn statement(&mut self) -> Result<Stmt, ParseError> {
        let mut line = self.begin()?;
        loop {
            let token = self.lexer.lex()?;
            if token.kind.is_eol() {
                return Ok(Stmt::Line(self.finish(&line, false)));
            }
            if token.kind != Kind::Open {
                self.extend(&mut line, &token);
                continue;
            }
            let mut block = LineBlock {
                comments: Comments::default(),
                start: Pos::at(line.start),
                lparen: Paren::at(token.start),
                tokens: self.tokens_from(line.run),
                lines: Vec::new(),
                rparen: Paren::at(0),
            };
            if self.lexer.peek().is_eol() {
                self.block_lines(&mut block)?;
                return Ok(Stmt::Block(Box::new(block)));
            }
            if self.lexer.peek() != Kind::Close {
                self.tokens.push(token.text);
                continue;
            }
            let rparen = self.lexer.lex()?;
            if self.lexer.peek().is_eol() {
                self.lexer.lex()?;
                block.rparen = Paren::at(rparen.start);
                return Ok(Stmt::Block(Box::new(block)));
            }
            self.tokens.extend([token.text, rparen.text]);
        }
    }

    /// Parses the lines of a block after its `(`, to the line ending
    /// after its `)`. A blank line between lines is kept as an empty
    /// comment.
    fn block_lines(&mut self, block: &mut LineBlock) -> Result<(), ParseError> {
        // Where the comments that wait for a line or for the `)` start.
        let mut first = self.comments.len();
        loop {
            match self.lexer.peek() {
                Kind::EolComment => {
                    self.lexer.lex()?;
                }
                Kind::Newline => {
                    self.lexer.lex()?;
                    self.blank_line(first, block.lines.is_empty());
                }
                Kind::Comment => {
                    let token = self.lexer.lex()?;
                    self.comments.push(whole_line(&token));
                }
                Kind::Eof => return self.unterminated(block),
                Kind::Close => return self.close(block, first),
                Kind::Open | Kind::Word => {
                    let mut line = self.block_line()?;
                    line.comments.before = self.comments_from(first);
                    first = self.comments.len();
                    block.lines.push(line);
                }
            }
        }
    }

    /// Keeps a blank line of a block as an empty comment, unless it is
    /// before the first line of the block or after another blank line.
    /// `first` is where the comments that wait for a line start.
    fn blank_line(&mut self, first: usize, at_top: bool) {
        let waiting = self.comments.get(first..).unwrap_or_default();
        let after_text = waiting
            .last()
            .map_or(!at_top, |last| !last.token.is_empty());
        if after_text {
            self.comments.push(Comment::BLANK);
        }
    }

    /// The error for a block that the file ends in.
    fn unterminated(&self, block: &LineBlock) -> Result<(), ParseError> {
        let Position { line, rune, .. } = self.lexer.position(block.start.byte());
        let name = self.lexer.name();
        self.lexer.fail(&format!(
            "syntax error (unterminated block started at {name}:{line}:{rune})"
        ))
    }

    /// Ends a block at its `)`, which takes the comments from the comment
    /// `first` on. A blank line alone before the `)` is dropped.
    fn close(&mut self, block: &mut LineBlock, first: usize) -> Result<(), ParseError> {
        block.rparen = Paren::at(self.lexer.lex()?.start);
        if self.comments.get(first..) == Some(&[Comment::BLANK]) {
            self.comments.truncate(first);
        }
        block.rparen.comments.before = self.comments_from(first);
        if !self.lexer.peek().is_eol() {
            return self
                .lexer
                .fail("syntax error (expected newline after closing paren)");
        }
        self.lexer.lex()?;
        block.lines.shrink_to_fit();
        Ok(())
    }

    /// Parses one line inside a block. Every token to the end of the
    /// line is part of it, parentheses included.
    fn block_line(&mut self) -> Result<Line, ParseError> {
        let mut line = self.begin()?;
        loop {
            let token = self.lexer.lex()?;
            if token.kind.is_eol() {
                return Ok(self.finish(&line, true));
            }
            self.extend(&mut line, &token);
        }
    }
}

/// The end-of-line comments that are not handed to a node yet: those
/// before `left` in `eol`. In the tree's list they come after `base`
/// other comments.
struct Unclaimed<'a> {
    source: &'a [u8],
    eol: &'a [Comment],
    left: usize,
    base: usize,
}

impl Unclaimed<'_> {
    /// The run of comments that start at or after the byte `end`, for a
    /// node that spans the bytes `start` to `end`. A node that spans
    /// lines takes none.
    fn take(&mut self, start: Pos, end: usize) -> Run {
        let span = self.source.get(start.byte()..end).unwrap_or_default();
        if span.contains(&b'\n') {
            return Run::default();
        }
        let waiting = self.eol.get(..self.left).unwrap_or_default();
        let after = waiting.iter().rev();
        let count = after
            .take_while(|comment| end <= comment.start.byte())
            .count();
        self.left -= count;
        Run::new(self.base + self.left, count)
    }

    /// [`take`](Self::take) for a parenthesis.
    fn take_paren(&mut self, paren: &mut Paren) {
        paren.comments.suffix = self.take(paren.pos, paren.pos.byte() + 1);
    }

    /// [`take`](Self::take) for a line.
    fn take_line(&mut self, line: &mut Line) {
        line.comments.suffix = self.take(line.start, line.end.byte());
    }
}

/// Hands each end-of-line comment to the node that ends before it on its
/// line, and returns the run of the comments that no node takes, which
/// go to the file.
///
/// The walk is from the last node to the first, so a comment goes to the
/// innermost and last node before it: after `x ( y` and `z ) // c`, to
/// the `)` and not to the block.
fn attach(stmts: &mut [Stmt], source: &[u8], eol: &[Comment], base: usize) -> Run {
    let mut unclaimed = Unclaimed {
        source,
        eol,
        left: eol.len(),
        base,
    };
    for stmt in stmts.iter_mut().rev() {
        match stmt {
            Stmt::Comments(block) => {
                block.comments.suffix = unclaimed.take(block.start, block.start.byte());
            }
            Stmt::Line(line) => unclaimed.take_line(line),
            Stmt::Block(block) => {
                let end = block.rparen.pos.byte() + 1;
                block.comments.suffix = unclaimed.take(block.start, end);
                unclaimed.take_paren(&mut block.rparen);
                block
                    .lines
                    .iter_mut()
                    .rev()
                    .for_each(|line| unclaimed.take_line(line));
                unclaimed.take_paren(&mut block.lparen);
            }
        }
    }
    Run::new(base, unclaimed.left)
}

#[cfg(test)]
mod tests {
    use super::check_size;

    #[test]
    fn a_file_the_offsets_cannot_hold_is_refused() {
        let limit = usize::try_from(u32::MAX).unwrap();
        assert_eq!(check_size("go.mod", limit - 1), Ok(()), "the largest file");
        let error = check_size("go.mod", limit).unwrap_err();
        assert_eq!(
            error.to_string(),
            "go.mod: file of 4294967295 bytes is too large: the limit is 4 GiB"
        );
    }
}
