//! Which comment group comes next, and how the groups that are due go
//! out between the pending white space and the next token.

use gosyntax::ast::{Comment, CommentGroup, Id, Pos};
use gosyntax::token::Token;

use super::doc::format_doc_comment;
use super::output::write_byte;
use super::prefix::{Last, write_comment, write_comment_prefix, write_comment_suffix};
use super::space::write_whitespace;
use super::{
    Comments, FAR, NO_EXTRA_BLANK, NO_EXTRA_LINEBREAK, Position, Printer, comment_size, is_line,
};

/// What writing the pending white space and comments did.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flushed {
    pub wrote_newline: bool,
    /// A formfeed was among the pending pieces and was not written.
    pub dropped_ff: bool,
}

/// Go's `commentsHaveNewline`: whether a group has a line break in it or
/// at its end. The positions may be wrong, so the text is read too.
fn comments_have_newline(p: &Printer<'_>, list: &[Comment]) -> bool {
    let line = list.first().map(|&first| p.line_for(p.slash(first)));
    list.iter().any(|&comment| {
        let text = p.raw(comment);
        Some(p.line_for(p.slash(comment))) != line || is_line(text) || text.contains(&b'\n')
    })
}

/// Go's `nextComment`.
pub fn next_comment(p: &mut Printer<'_>) {
    while let Some(group) = p.comments.get(p.next.index) {
        p.next.index += 1;
        let list = p.source.tree.list(group.list);
        if let Some(&first) = list.first() {
            p.next.group = Some(group);
            p.next.offset = p.pos_for(p.slash(first)).offset;
            p.next.newline = comments_have_newline(p, list);
            return;
        }
    }
    p.next.offset = FAR;
}

/// Go's `commentBefore`: whether the next group is before `next` in the
/// source and can be printed without ending a statement.
pub const fn comment_before(p: &Printer<'_>, next: Position) -> bool {
    p.next.offset < next.offset && (!p.implied_semi || !p.next.newline)
}

/// Go's `commentSizeBefore`: the size of the comments on the same line
/// before `next`.
pub fn comment_size_before(p: &mut Printer<'_>, next: Position) -> usize {
    let saved = p.next;
    let mut size = 0;
    while comment_before(p, next) {
        let list = p
            .next
            .group
            .map_or(&[][..], |group| p.source.tree.list(group.list));
        let sizes = list.iter().map(|&comment| comment_size(comment));
        size += usize::try_from(sizes.sum::<u32>()).unwrap_or(usize::MAX);
        next_comment(p);
    }
    p.next = saved;
    size
}

/// Go's `setComment`: makes `group` the next comment when a node is
/// printed without the comments of its file.
pub fn set_comment(p: &mut Printer<'_>, group: Option<Id<CommentGroup>>) {
    let Some(group) = group.filter(|_| matches!(p.comments, Comments::Node(_))) else {
        return;
    };
    let group = p.source.tree.get(group);
    if p.comments.get(p.next.index).is_some() {
        // A group is still waiting behind the one that is due. Print
        // what is before this one and forget the rest.
        let first = p.source.tree.list(group.list).first();
        let start = first.map_or(Pos::NONE, |&first| p.slash(first));
        flush(p, p.pos_for(start), Token::Illegal);
    }
    p.comments = Comments::Node(Some(group));
    p.next.index = 0;
    // A group that is due and not printed yet stays the next one.
    if p.next.offset == FAR {
        next_comment(p);
    }
}

/// Whether the group `list` is a doc comment that gofmt writes again: it
/// starts a line and the next token, which is not a name, follows it
/// directly. The comment of an `import "C"` is cgo's and stays.
fn is_doc(p: &Printer<'_>, group: &[Comment], next: Position, tok: Token) -> bool {
    let (Some(&first), Some(&last)) = (group.first(), group.last()) else {
        return false;
    };
    tok != Token::Ident
        && p.last_tok != Token::Import
        && p.pos_for(p.slash(first)).column == 1
        && p.pos_for(p.comment_end(last).plus(1)) == next
}

/// What [`write_group`] did with a group.
enum Group {
    /// It was a doc comment that is empty in the standard form, and
    /// nothing is left of it.
    Gone,
    /// It is written. The comment is the last one written so far.
    Written(Option<Last>),
}

/// Writes the comments of `group` before `next`. `prev` is the last
/// comment written before them.
fn write_group(
    p: &mut Printer<'_>,
    group: &[Comment],
    next: Position,
    tok: Token,
    prev: Option<Last>,
) -> Group {
    let mut last = prev;
    let rewritten = is_doc(p, group, next, tok).then(|| format_doc_comment(p.source.src, group));
    let first = group.first().map_or(Pos::NONE, |&first| p.slash(first));
    if let Some(Some(lines)) = &rewritten {
        if lines.is_empty() {
            // Keep the white space before the comment that is gone.
            write_comment_prefix(p, p.pos_for(first), next, last, tok);
            return Group::Gone;
        }
        for line in lines {
            write_comment_prefix(p, p.pos_for(first), next, last, tok);
            write_comment(p, first, line);
            last = Some(Last::of(first, line));
        }
    } else {
        for &comment in group {
            let text = comment.text(p.source.src);
            let slash = p.slash(comment);
            write_comment_prefix(p, p.pos_for(slash), next, last, tok);
            write_comment(p, slash, &text);
            last = Some(Last::of(slash, &text));
        }
    }
    if let Some(&end) = group.last().filter(|_| rewritten.is_some()) {
        // The source goes on where the comment ended there.
        last = Some(Last::of(p.slash(end), p.raw(end)));
        p.pos = p.pos_for(p.comment_end(end));
        p.last = p.pos;
    }
    Group::Written(last)
}

/// Go's `intersperseComments`: writes every comment before `next`, the
/// position of the token `tok`, mixed with the pending white space.
fn intersperse_comments(p: &mut Printer<'_>, next: Position, tok: Token) -> Flushed {
    let mut last = None;
    while comment_before(p, next) {
        let group = p
            .next
            .group
            .map_or(&[][..], |group| p.source.tree.list(group.list));
        let Group::Written(written) = write_group(p, group, next, tok, last) else {
            // Printing goes on at `next`. No comment can be before it.
            p.pos = next;
            p.last = next;
            next_comment(p);
            return write_comment_suffix(p, false);
        };
        last = written;
        next_comment(p);
    }
    let Some(last) = last else {
        return Flushed::default();
    };
    let mut needs_linebreak = false;
    if wants_separator(p, last, next, tok) {
        // A blank, or a line break where one is pending outside a
        // composite literal.
        if p.pending.has_linebreak() && p.mode & NO_EXTRA_LINEBREAK == 0 && p.level == 0 {
            needs_linebreak = true;
        } else {
            write_byte(p, b' ', 1);
        }
    }
    // A line break follows a `//` comment, and comes before the end of
    // the file and before a closing brace.
    if last.line || tok == Token::Eof || tok == Token::Rbrace && p.mode & NO_EXTRA_LINEBREAK == 0 {
        needs_linebreak = true;
    }
    write_comment_suffix(p, needs_linebreak)
}

/// Whether something separates the `/* */` comment `last` from the token
/// `tok` on the same line: not before a comma, and not before a closing
/// token unless its opening token is just before the comment.
fn wants_separator(p: &Printer<'_>, last: Last, next: Position, tok: Token) -> bool {
    p.mode & NO_EXTRA_BLANK == 0
        && !last.line
        && p.line_for(last.slash) == next.line
        && tok != Token::Comma
        && (tok != Token::Rparen || p.prev_open == Token::Lparen)
        && (tok != Token::Rbrack || p.prev_open == Token::Lbrack)
}

/// Go's `flush`: writes the pending comments and white space that are
/// before `next`, the position of the token `tok`.
pub fn flush(p: &mut Printer<'_>, next: Position, tok: Token) -> Flushed {
    if comment_before(p, next) {
        return intersperse_comments(p, next, tok);
    }
    write_whitespace(p, p.pending.len());
    Flushed::default()
}
