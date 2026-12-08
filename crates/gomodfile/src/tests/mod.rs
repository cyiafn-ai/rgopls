//! The tests of Go's `read_test.go` that are about syntax, and a
//! comparison with the Go package itself on recorded answers.

mod corpus;
mod fixtures;
mod golden;
mod shapes;

use std::fmt::Write as _;

use gosyntax::literal::quote_bytes;

use super::{Comments, FileSyntax, Line, Position, Stmt, format, parse};

/// A position as `line:rune:byte`.
fn place(pos: Position) -> String {
    format!("{}:{}:{}", pos.line, pos.rune, pos.byte)
}

/// Writes the comments of a node and ends its line.
fn comments(out: &mut String, file: &FileSyntax, comments: &Comments) {
    let groups = [("before", &comments.before), ("suffix", &comments.suffix)];
    for (name, list) in groups {
        for comment in list {
            let start = place(comment.start);
            let token = quote_bytes(file.text(comment.token));
            write!(out, " {name}({start} {} {token})", comment.suffix).unwrap();
        }
    }
    out.push('\n');
}

/// Writes the tokens of a node, quoted.
fn tokens(out: &mut String, file: &FileSyntax, list: &[super::Text]) {
    for &token in list {
        write!(out, " {}", quote_bytes(file.text(token))).unwrap();
    }
}

/// Writes one line of tokens.
fn line(out: &mut String, file: &FileSyntax, line: &Line) {
    let (start, end) = (place(line.start), place(line.end));
    write!(out, "line {start} {end} {}", line.in_block).unwrap();
    tokens(out, file, &line.tokens);
    comments(out, file, &line.comments);
}

/// Everything [`parse()`] and [`format()`] make of `text`, in the form that
/// `tools/gofixtures` writes for Go: the error and its position, or one
/// line for each node with its positions, tokens and comments, and then
/// the formatted file.
fn dump(text: &[u8]) -> String {
    let file = match parse("go.mod", text) {
        Ok(file) => file,
        Err(error) => return format!("error 1 {} {error}", place(error.pos)),
    };
    let mut out = format!("file {}", file.name);
    comments(&mut out, &file, &file.comments);
    for stmt in &file.stmts {
        match stmt {
            Stmt::Comments(block) => {
                write!(out, "comments {}", place(block.start)).unwrap();
                comments(&mut out, &file, &block.comments);
            }
            Stmt::Line(one) => line(&mut out, &file, one),
            Stmt::Block(block) => {
                write!(out, "block {}", place(block.start)).unwrap();
                tokens(&mut out, &file, &block.tokens);
                comments(&mut out, &file, &block.comments);
                write!(out, "lparen {}", place(block.lparen.pos)).unwrap();
                comments(&mut out, &file, &block.lparen.comments);
                for one in &block.lines {
                    line(&mut out, &file, one);
                }
                write!(out, "rparen {}", place(block.rparen.pos)).unwrap();
                comments(&mut out, &file, &block.rparen.comments);
            }
        }
        let (start, end) = stmt.span();
        writeln!(out, "span {} {}", place(start), place(end)).unwrap();
    }
    write!(out, "format {}", quote_bytes(&format(&file))).unwrap();
    out
}
