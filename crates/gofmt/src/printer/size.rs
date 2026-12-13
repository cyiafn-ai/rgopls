//! How long a node is when it is printed on one line, and function
//! bodies, which are on one line when they are short.

use gosyntax::ast::{BlockStmt, Node, Pos, Stmt};
use gosyntax::token::Token;
use tabwriter::ESCAPE;

use super::comments::{comment_size_before, flush, next_comment};
use super::exprs::expr;
use super::items::{set_pos, space, toggle, token};
use super::space::Space;
use super::stmts::{Body, block, stmt};
use super::{END_OF_FILE, FAR, NO_EXTRA_LINEBREAK, Printer};
use crate::{Config, Mode};

/// The output of a printer that formats nothing: the size of a node must
/// not depend on a style.
const RAW: Config = Config {
    mode: Mode::RAW_FORMAT,
    tabwidth: 0,
    indent: 0,
};

/// Prints `node` alone, without the comments of the file, and returns
/// the size of the result when it is one line.
fn measure(p: &mut Printer<'_>, node: Node) -> Option<usize> {
    let mut sub = Printer::new(RAW, p.source, 64);
    sub.sorted = p.sorted;
    sub.stack = p.stack;
    sub.places = p.places;
    sub.node_sizes = std::mem::take(&mut p.node_sizes);
    next_comment(&mut sub);
    if let Node::Expr(x) = node {
        expr(&mut sub, x);
    } else if let Node::Stmt(s) = node {
        if matches!(s.kind(), Stmt::Labeled(_)) {
            sub.indent = 1;
        }
        stmt(&mut sub, s, false);
    }
    sub.implied_semi = false;
    flush(&mut sub, END_OF_FILE, Token::Eof);
    p.node_sizes = std::mem::take(&mut sub.node_sizes);
    p.stack.join(sub.stack);
    // What Go's trimmer would leave, without running it: a line break
    // stays one, and on one line it drops the escapes and the blanks and
    // tabs at the end. Go also moves build lines here, which a printer
    // without the comments of the file only has with a `//` comment, and
    // a line break follows that.
    let out = &sub.output;
    if out.iter().any(|&byte| byte == b'\n' || byte == 0x0c) {
        return None;
    }
    let trailing = out
        .iter()
        .rev()
        .take_while(|&&byte| matches!(byte, b' ' | b'\t' | 0x0b));
    let escapes: usize = out.iter().map(|&byte| usize::from(byte == ESCAPE)).sum();
    Some(out.len() - trailing.count() - escapes)
}

/// Go's `nodeSize`: the size of `node` printed on one line, when that
/// is `max_size` at most, and a larger number when it is longer or has
/// a line break. A size is taken once for a node.
pub fn node_size(p: &mut Printer<'_>, node: Node, max_size: usize) -> usize {
    if let Some(&size) = p.node_sizes.get(&node) {
        return size;
    }
    // A node inside this one that asks for this size again gets "too
    // long", which ends what could run forever.
    p.node_sizes.insert(node, max_size + 1);
    let size = measure(p, node).filter(|&size| size <= max_size);
    if let Some(size) = size {
        p.node_sizes.insert(node, size);
    }
    size.unwrap_or(max_size + 1)
}

/// Go's `bodySize`: about the size of the block `b` on one line.
fn body_size(p: &mut Printer<'_>, b: BlockStmt, max_size: usize) -> usize {
    let list = p.source.tree.list(b.list);
    let (lbrace, rbrace) = (b.lbrace, b.rbrace);
    let two_lines =
        lbrace.is_valid() && rbrace.is_valid() && p.line_for(lbrace) != p.line_for(rbrace);
    if two_lines || list.len() > 5 {
        // Braces on two lines or many statements stay on several lines.
        return max_size + 1;
    }
    let mut size = comment_size_before(p, p.pos_for(rbrace));
    for (at, &s) in list.iter().enumerate() {
        if size > max_size {
            break;
        }
        // A semicolon and a blank are between two statements.
        size += if at > 0 { 2 } else { 0 };
        size += node_size(p, s.into(), max_size);
    }
    size
}

/// Go's `funcBody`: the body `b` after a function header of the size
/// `header_size`. A body that is short and simple enough goes on the
/// line of the header, with `sep` before it. Any other gets its opening
/// brace there and a line for each statement and for its closing brace.
pub fn func_body(p: &mut Printer<'_>, header_size: isize, sep: Space, b: Option<BlockStmt>) {
    const MAX_SIZE: usize = 100;
    let Some(b) = b else {
        return;
    };
    // A body is outside any composite literal that it is in.
    let level = std::mem::take(&mut p.level);
    let size = header_size.saturating_add(body_size(p, b, MAX_SIZE).cast_signed());
    if size <= MAX_SIZE.cast_signed() {
        space(p, sep);
        set_pos(p, b.lbrace);
        token(p, Token::Lbrace);
        let list = p.source.tree.list(b.list);
        for (at, &s) in list.iter().enumerate() {
            if at > 0 {
                token(p, Token::Semicolon);
            }
            space(p, Space::Blank);
            stmt(p, s, at + 1 == list.len());
        }
        if !list.is_empty() {
            space(p, Space::Blank);
        }
        toggle(p, NO_EXTRA_LINEBREAK);
        set_pos(p, b.rbrace);
        token(p, Token::Rbrace);
        toggle(p, NO_EXTRA_LINEBREAK);
    } else {
        space(p, Space::Blank);
        block(p, b, Body::Indented);
    }
    p.level = level;
}

/// Go's `distanceFrom`: how many columns the output is past the column
/// `start_col`, where the thing at `start` in the source was written,
/// when the printer is still on the source line of `start`.
pub fn distance_from(p: &Printer<'_>, start: Pos, start_col: isize) -> isize {
    if start.is_valid() && p.pos.is_valid() && p.pos_for(start).line == p.pos.line {
        p.out.column - start_col
    } else {
        FAR
    }
}
