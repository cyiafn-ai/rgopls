//! The parser: tokens to the tree, as `parse` of Go's `modfile/read.go`.

use crate::fault::ParseError;
use crate::lex::{Kind, Lexer, Token};
use crate::tree::{
    Comment, CommentBlock, Comments, FileSyntax, Line, LineBlock, Paren, Position, Stmt,
};

/// Parses a `go.mod` or `go.work` file into its syntax tree. `name` is
/// only for messages.
///
/// # Errors
///
/// The first thing that is not the syntax of such a file, with Go's
/// message and position.
pub fn parse(name: &str, data: &[u8]) -> Result<FileSyntax, ParseError> {
    let mut lexer = Lexer::new(name, data)?;
    let stmts = file(&mut lexer)?;
    let mut file = FileSyntax {
        name: name.to_owned(),
        comments: Comments::default(),
        stmts,
        bytes: data.to_vec(),
    };
    attach(&mut file, lexer.into_comments());
    Ok(file)
}

/// A whole-line comment as the tree keeps it.
const fn whole_line(token: &Token) -> Comment {
    Comment {
        start: token.pos,
        token: token.text,
        suffix: false,
    }
}

/// Parses the statements of a file. Comments directly before a statement
/// go to it, and others make a statement of their own.
fn file(lexer: &mut Lexer<'_>) -> Result<Vec<Stmt>, ParseError> {
    let mut stmts = Vec::new();
    let mut pending: Option<CommentBlock> = None;
    loop {
        match lexer.peek() {
            Kind::Newline => {
                lexer.lex()?;
                stmts.extend(pending.take().map(Stmt::Comments));
            }
            Kind::Comment => {
                let token = lexer.lex()?;
                let block = pending.get_or_insert_with(|| CommentBlock {
                    comments: Comments::default(),
                    start: token.pos,
                });
                block.comments.before.push(whole_line(&token));
            }
            Kind::Eof => {
                stmts.extend(pending.take().map(Stmt::Comments));
                return Ok(stmts);
            }
            Kind::EolComment | Kind::Open | Kind::Close | Kind::Word => {
                let mut stmt = statement(lexer)?;
                if let Some(block) = pending.take() {
                    stmt.comments_mut().before = block.comments.before;
                }
                stmts.push(stmt);
            }
        }
    }
}

/// Parses one top-level statement: a line, or a block when a `(` ends
/// the line. A `(` elsewhere is a token like any other.
fn statement(lexer: &mut Lexer<'_>) -> Result<Stmt, ParseError> {
    let first = lexer.lex()?;
    let mut line = Line {
        start: first.pos,
        tokens: vec![first.text],
        end: first.end,
        ..Line::default()
    };
    loop {
        let token = lexer.lex()?;
        if token.kind.is_eol() {
            return Ok(Stmt::Line(line));
        }
        if token.kind != Kind::Open {
            line.tokens.push(token.text);
            line.end = token.end;
            continue;
        }
        if lexer.peek().is_eol() {
            let block = LineBlock {
                start: line.start,
                tokens: line.tokens,
                lparen: paren_at(token.pos),
                ..LineBlock::default()
            };
            return block_lines(lexer, block).map(|block| Stmt::Block(Box::new(block)));
        }
        if lexer.peek() != Kind::Close {
            line.tokens.push(token.text);
            continue;
        }
        let rparen = lexer.lex()?;
        if lexer.peek().is_eol() {
            lexer.lex()?;
            let block = LineBlock {
                start: line.start,
                tokens: line.tokens,
                lparen: paren_at(token.pos),
                rparen: paren_at(rparen.pos),
                ..LineBlock::default()
            };
            return Ok(Stmt::Block(Box::new(block)));
        }
        line.tokens.extend([token.text, rparen.text]);
    }
}

/// A parenthesis at `pos` with no comments yet.
fn paren_at(pos: Position) -> Paren {
    Paren {
        comments: Comments::default(),
        pos,
    }
}

/// Parses the lines of a block after its `(`, to the line ending after
/// its `)`. A blank line between lines is kept as an empty comment.
fn block_lines(lexer: &mut Lexer<'_>, mut block: LineBlock) -> Result<LineBlock, ParseError> {
    let mut comments: Vec<Comment> = Vec::new();
    loop {
        match lexer.peek() {
            Kind::EolComment => {
                lexer.lex()?;
            }
            Kind::Newline => {
                lexer.lex()?;
                let after_text = comments
                    .last()
                    .map_or(!block.lines.is_empty(), |last| !last.token.is_empty());
                if after_text {
                    comments.push(Comment::default());
                }
            }
            Kind::Comment => comments.push(whole_line(&lexer.lex()?)),
            Kind::Eof => {
                let Position { line, rune, .. } = block.start;
                let started = format!("{}:{line}:{rune}", lexer.name());
                return lexer.fail(&format!(
                    "syntax error (unterminated block started at {started})"
                ));
            }
            Kind::Close => {
                block.rparen.pos = lexer.lex()?.pos;
                if comments == [Comment::default()] {
                    comments.clear();
                }
                block.rparen.comments.before = comments;
                if !lexer.peek().is_eol() {
                    return lexer.fail("syntax error (expected newline after closing paren)");
                }
                lexer.lex()?;
                return Ok(block);
            }
            Kind::Open | Kind::Word => {
                let mut line = block_line(lexer)?;
                line.comments.before = std::mem::take(&mut comments);
                block.lines.push(line);
            }
        }
    }
}

/// Parses one line inside a block. Every token to the end of the line is
/// part of it, parentheses included.
fn block_line(lexer: &mut Lexer<'_>) -> Result<Line, ParseError> {
    let first = lexer.lex()?;
    let mut line = Line {
        start: first.pos,
        tokens: vec![first.text],
        in_block: true,
        end: first.end,
        ..Line::default()
    };
    loop {
        let token = lexer.lex()?;
        if token.kind.is_eol() {
            return Ok(line);
        }
        line.tokens.push(token.text);
        line.end = token.end;
    }
}

/// Hands each end-of-line comment to the node that ends before it on its
/// line. A comment that no node takes goes to the file.
///
/// The walk is from the last node to the first, so a comment goes to the
/// innermost and last node before it: after `x ( y` and `z ) // c`, to
/// the `)` and not to the block.
fn attach(file: &mut FileSyntax, mut pending: Vec<Comment>) {
    for stmt in file.stmts.iter_mut().rev() {
        match stmt {
            Stmt::Comments(block) => {
                take(&mut block.comments, block.start, block.start, &mut pending);
            }
            Stmt::Line(line) => take(&mut line.comments, line.start, line.end, &mut pending),
            Stmt::Block(block) => attach_block(block, &mut pending),
        }
    }
    file.comments.before.append(&mut pending);
}

/// [`attach`] for a block: the block itself, then its parts from the
/// last to the first.
fn attach_block(block: &mut LineBlock, pending: &mut Vec<Comment>) {
    let LineBlock {
        comments,
        start,
        lparen,
        lines,
        rparen,
        ..
    } = block;
    take(comments, *start, rparen.pos.after_paren(), pending);
    take(
        &mut rparen.comments,
        rparen.pos,
        rparen.pos.after_paren(),
        pending,
    );
    for line in lines.iter_mut().rev() {
        take(&mut line.comments, line.start, line.end, pending);
    }
    take(
        &mut lparen.comments,
        lparen.pos,
        lparen.pos.after_paren(),
        pending,
    );
}

/// Moves the comments that start at or after `end` from `pending` to a
/// node that spans `start` to `end`, unless the node spans lines.
fn take(comments: &mut Comments, start: Position, end: Position, pending: &mut Vec<Comment>) {
    if start.line != end.line {
        return;
    }
    while let Some(comment) = pending.pop_if(|last| end.byte <= last.start.byte) {
        comments.suffix.push(comment);
    }
    comments.suffix.reverse();
}
