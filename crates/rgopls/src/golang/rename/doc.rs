//! What a renaming reads in comments: gopls's `docComment`,
//! `docCommentPosToIdent`, the words of a doc comment that name the
//! renamed object (`\bname\b`) and its doc links (`docLinkPattern`).
//! Go's regular expressions are matched by hand: their `\b` and `\w`
//! know ASCII letters, digits and `_` alone.

use gosyntax::ast::{CommentGroup, Decl, Id, Ident, Node, Pos, Spec, Stmt, StmtId, Tree, tool_len};
use gosyntax::token::Token;

use super::super::File;
use super::super::find::{innermost, inspect};

/// Whether `byte` is a character of Go's `\w`.
const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether `\b` holds at `at` of `text`: a character of `\w` on one
/// side and none on the other. A character of more than one byte is
/// no character of `\w`, and none of its bytes is either.
fn boundary(text: &[u8], at: usize) -> bool {
    let before = at
        .checked_sub(1)
        .and_then(|before| text.get(before))
        .is_some_and(|&byte| is_word(byte));
    let after = text.get(at).is_some_and(|&byte| is_word(byte));
    before != after
}

/// Where `text` has `name` as a word, `\bname\b`, from left to right
/// without overlaps, each as its start and end.
pub fn words(text: &[u8], name: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    if name.is_empty() {
        return found;
    }
    let mut at = 0;
    while let Some(part) = text.get(at..) {
        let Some(off) = part.windows(name.len()).position(|window| window == name) else {
            break;
        };
        let start = at + off;
        let end = start + name.len();
        if boundary(text, start) && boundary(text, end) {
            found.push((start, end));
            at = end;
        } else {
            at = start + 1;
        }
    }
    found
}

/// What a doc link names: gopls's `docLinkPattern` of a qualifier,
/// such as `pkg.` or nothing, a name, and whether that name is of a
/// type or a package, whose link may name a part of it after a dot.
#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    /// The text before the name.
    pub qualifier: &'a [u8],
    /// The name.
    pub name: &'a [u8],
    /// Whether `.part` may follow the name.
    pub dotted: bool,
}

/// Where the names of the doc links of `link` are in `text`, from
/// left to right: Go's regular expression
/// `\[\*?qualifier(name)(?:\.\w+)*\](?:[^:]|$)`, without the part
/// after the name for a link that is not dotted. The character after
/// the bracket is part of a match, so a link right after another is
/// none.
pub fn link_names(text: &[u8], link: Link<'_>) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(off) = text
        .get(at..)
        .and_then(|rest| rest.iter().position(|&b| b == b'['))
    {
        let open = at + off;
        if let Some(end) = link_end(text, open, link) {
            let start = open + 1 + usize::from(text.get(open + 1) == Some(&b'*'));
            let start = start + link.qualifier.len();
            found.push((start, start + link.name.len()));
            at = end;
        } else {
            at = open + 1;
        }
    }
    found
}

/// The end of the match of `link` whose `[` is at `open` of `text`.
fn link_end(text: &[u8], open: usize, link: Link<'_>) -> Option<usize> {
    let mut next = open + 1;
    if text.get(next) == Some(&b'*') {
        next += 1;
    }
    for part in [link.qualifier, link.name] {
        if !text.get(next..)?.starts_with(part) {
            return None;
        }
        next += part.len();
    }
    while link.dotted
        && text.get(next) == Some(&b'.')
        && text.get(next + 1).is_some_and(|&byte| is_word(byte))
    {
        next += 1;
        while text.get(next).is_some_and(|&byte| is_word(byte)) {
            next += 1;
        }
    }
    match text.get(next..) {
        Some([b']']) => Some(next + 1),
        Some([b']', b':', ..]) | None => None,
        Some([b']', ..]) => Some(next + 2),
        Some(_) => None,
    }
}

/// Whether `text`, a comment, is a directive: gopls's `isDirective`,
/// which is Go's without `//extern` and `//export`: `//line ` or
/// `//tool:word` with lower-case letters and digits.
pub fn is_directive(text: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(b"//").filter(|_| text.len() >= 3) else {
        return false;
    };
    rest.starts_with(b"line ") || tool_len(rest).is_some()
}

/// The nodes from the file down to the identifier `id` of `file`.
pub fn path_to(file: &File, id: Id<Ident>) -> Vec<Node> {
    let tree = file.tree();
    let ident = tree.get(id);
    innermost(tree, file.src().len(), ident.pos, tree.end(id))
}

/// The doc comment of what the identifier that `path` ends with
/// declares: gopls's `docComment`. A variable declared with `:=` has
/// the comments that end on the line above it.
pub fn doc_comment(file: &File, path: &[Node]) -> Option<Id<CommentGroup>> {
    let tree = file.tree();
    let Some(&Node::Expr(name)) = path.last() else {
        return None;
    };
    for &node in path.iter().rev() {
        match node {
            Node::Decl(decl) => {
                return match decl.kind() {
                    Decl::Func(func) => tree.get(func).doc,
                    Decl::Gen(gen_decl) => tree.get(gen_decl).doc,
                    Decl::Bad(_) => None,
                };
            }
            Node::Field(field) => return tree.get(field).doc,
            Node::Spec(spec) => match spec.kind() {
                Spec::Type(spec) => {
                    if let Some(doc) = tree.get(spec).doc {
                        return Some(doc);
                    }
                }
                Spec::Value(spec) => {
                    if let Some(doc) = tree.get(spec).doc {
                        return Some(doc);
                    }
                }
                Spec::Import(_) => return None,
            },
            Node::Expr(x) if x == name => {}
            Node::Stmt(stmt) => return above(file, stmt, tree.pos(name)),
            Node::Expr(_)
            | Node::FieldList(_)
            | Node::Comment(_)
            | Node::CommentGroup(_)
            | Node::File => return None,
        }
    }
    None
}

/// The comments that end on the line above `pos` where `stmt` is a
/// short variable declaration, the first in the file.
fn above(file: &File, stmt: StmtId, pos: Pos) -> Option<Id<CommentGroup>> {
    let tree = file.tree();
    let Stmt::Assign(assign) = stmt.kind() else {
        return None;
    };
    if tree.get(assign).tok != Token::Define {
        return None;
    }
    let line = file.line(pos);
    tree.ids::<CommentGroup>()
        .find(|&group| tree.pos(group) <= pos && file.line(tree.end(group)) + 1 == line)
}

/// The identifier under the last node of `path` whose doc comment has
/// its name as a word around the part from `start` to `end`: gopls's
/// `docCommentPosToIdent`.
pub fn ident_of_doc(file: &File, path: &[Node], (start, end): (Pos, Pos)) -> Option<Id<Ident>> {
    let tree = file.tree();
    let root = *path.last()?;
    let mut idents = Vec::new();
    inspect(tree, root, |node| {
        if let Node::Expr(x) = node
            && let gosyntax::ast::Expr::Ident(id) = x.kind()
        {
            idents.push(id);
        }
        true
    });
    idents
        .into_iter()
        .find(|&id| names_at(file, id, (start, end)))
}

/// Whether the doc comment of the identifier `id` has its name as a
/// word around the part from `start` to `end`.
fn names_at(file: &File, id: Id<Ident>, (start, end): (Pos, Pos)) -> bool {
    let tree = file.tree();
    let ident = tree.get(id);
    let Some(doc) = doc_comment(file, &path_to(file, id)) else {
        return false;
    };
    if !(tree.pos(doc) <= start && end < tree.end(doc)) {
        return false;
    }
    let name = ident.name(file.src());
    tree.list(tree.get(doc).list)
        .iter()
        .enumerate()
        .any(|(at, _)| {
            let comment = comment_at(tree, doc, at);
            let (from, to) = (tree.pos(comment), tree.end(comment));
            let text = slice(file.src(), from, to);
            if is_directive(text) || !(from <= start && end < to) {
                return false;
            }
            words(text, name).into_iter().any(|(first, last)| {
                at_offset(from, first) <= start && end <= at_offset(from, last)
            })
        })
}

/// The position `off` bytes after `pos`.
pub fn at_offset(pos: Pos, off: usize) -> Pos {
    pos.plus(u32::try_from(off).unwrap_or(u32::MAX))
}

/// The comment at `at` of the group `group`, as a node.
pub fn comment_at(tree: &Tree, group: Id<CommentGroup>, at: usize) -> Node {
    let list = tree.get(group).list;
    Node::Comment(list.id(at))
}

/// The bytes of `src` from `from` up to `to`.
pub fn slice(src: &[u8], from: Pos, to: Pos) -> &[u8] {
    src.get(from.offset()..to.offset()).unwrap_or_default()
}
