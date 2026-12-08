//! The tests of Go's `read_test.go` that are about syntax, and a
//! comparison with the Go package itself on recorded answers.

mod corpus;
mod directives;
mod fixtures;
mod golden;
mod rules;
mod shapes;

use std::fmt::Write as _;

use gosyntax::literal::{quote_bytes, unquote_bytes};

use super::tree::Position;
use super::{Comments, FileSyntax, Line, Pos, Run, Stmt, format, parse};

/// A place as `line:rune:byte`.
fn place(file: &FileSyntax, pos: Pos) -> String {
    let at = file.position(pos);
    format!("{}:{}:{}", at.line, at.rune, at.byte)
}

/// Writes the comments of a node and ends its line.
fn comments(out: &mut String, file: &FileSyntax, comments: &Comments) {
    listed(out, file, "before", file.comments(comments.before));
    listed(out, file, "suffix", file.comments(comments.suffix));
    out.push('\n');
}

/// Writes comments, each with the name of its list.
fn listed(out: &mut String, file: &FileSyntax, name: &str, list: &[super::Comment]) {
    for comment in list {
        let start = place(file, comment.start);
        let token = quote_bytes(file.text(comment.token));
        write!(out, " {name}({start} {} {token})", comment.suffix).unwrap();
    }
}

/// Writes the tokens of a node, quoted.
fn tokens(out: &mut String, file: &FileSyntax, run: Run) {
    for &token in file.tokens(run) {
        write!(out, " {}", quote_bytes(file.text(token))).unwrap();
    }
}

/// Writes one line of tokens.
fn line(out: &mut String, file: &FileSyntax, line: &Line) {
    let (start, end) = (place(file, line.start), place(file, line.end));
    write!(out, "line {start} {end} {}", line.in_block).unwrap();
    tokens(out, file, line.tokens);
    comments(out, file, &line.comments);
}

/// Everything [`parse()`] and [`format()`] make of `text`, in the form that
/// `tools/gofixtures` writes for Go: the error and its position, or one
/// line for each node with its positions, tokens and comments, and then
/// the formatted file.
fn dump(text: &[u8]) -> String {
    let file = match parse("go.mod", text) {
        Ok(file) => file,
        Err(error) => {
            let at = error.pos();
            return format!("error 1 {}:{}:{} {error}", at.line, at.rune, at.byte);
        }
    };
    let mut out = format!("file {}", file.name());
    listed(&mut out, &file, "before", file.before());
    out.push('\n');
    for stmt in file.stmts() {
        match stmt {
            Stmt::Comments(block) => {
                write!(out, "comments {}", place(&file, block.start)).unwrap();
                comments(&mut out, &file, &block.comments);
            }
            Stmt::Line(one) => line(&mut out, &file, one),
            Stmt::Block(block) => {
                write!(out, "block {}", place(&file, block.start)).unwrap();
                tokens(&mut out, &file, block.tokens);
                comments(&mut out, &file, &block.comments);
                write!(out, "lparen {}", place(&file, block.lparen.pos)).unwrap();
                comments(&mut out, &file, &block.lparen.comments);
                for one in &block.lines {
                    line(&mut out, &file, one);
                }
                write!(out, "rparen {}", place(&file, block.rparen.pos)).unwrap();
                comments(&mut out, &file, &block.rparen.comments);
            }
        }
        let (start, end) = stmt.span();
        let (start, end) = (Position::of(text, start), Position::of(text, end));
        writeln!(
            out,
            "span {}:{}:{} {}:{}:{}",
            start.line, start.rune, start.byte, end.line, end.rune, end.byte
        )
        .unwrap();
    }
    write!(out, "format {}", quote_bytes(&format(&file))).unwrap();
    out
}

/// What writes the crate's answer for a text.
type Dump = fn(&[u8]) -> String;

/// Compares what `dump` makes of each text of `recorded` with Go's answer
/// there. `recorded` is in the form that `tools/gofixtures` writes: a
/// text, a tab and the answer, both quoted, on each line. Returns how
/// many records there are, and the first few that differ.
fn compare(recorded: &[u8], dump: Dump) -> (usize, Vec<String>) {
    let mut different = Vec::new();
    let mut count = 0_usize;
    for record in recorded.split(|&byte| byte == b'\n') {
        let Some(tab) = record.iter().position(|&byte| byte == b'\t') else {
            continue;
        };
        let (text, want) = record.split_at(tab);
        let text = unquote_bytes(text).unwrap();
        let want = unquote_bytes(&want[1..]).unwrap();
        count += 1;
        let got = dump(&text);
        if got.as_bytes() != &*want && different.len() < 5 {
            let want = String::from_utf8_lossy(&want).into_owned();
            different.push(format!(
                "{}\n  go:\n{want}\n  rust:\n{got}",
                text.escape_ascii()
            ));
        }
    }
    (count, different)
}

/// Compares `dump` with the file of Go's answers that the environment
/// variable `variable` names, which has over 100,000 of them. Without the
/// variable there is nothing to do: the gate does not need Go.
fn compare_recorded(variable: &str, dump: Dump) {
    let Some(path) = std::env::var_os(variable) else {
        return;
    };
    let (count, different) = compare(&std::fs::read(path).unwrap(), dump);
    assert!(different.is_empty(), "{}", different.join("\n"));
    assert!(count > 100_000, "only {count} records");
}
