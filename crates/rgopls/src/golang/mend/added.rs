//! gopls's additions to the text of a file with syntax errors, each its
//! function of the same name in `parsego`. Each gives the new text, or
//! nothing where it adds nothing.

use gosyntax::ast::{BlockStmt, CommentGroup, Expr, Id, Node, SelectorExpr, Stmt, StmtId, Tree};
use gosyntax::scanner::{Mode, Scanner};
use gosyntax::token::Token;

use super::nodes::is_phantom;
use super::text::Text;

/// `{}` at the end of the line where the head of the block `block`
/// starts, where its `{` is missing: gopls's `fixMissingCurlies`.
pub fn missing_curlies(
    tree: &Tree,
    text: Text<'_>,
    block: Id<BlockStmt>,
    parent: Node,
) -> Option<Vec<u8>> {
    let lbrace = tree.get(block).lbrace;
    if lbrace.is_valid() {
        let at = text.offset(lbrace)?;
        if text.src.get(at) == Some(&b'{') {
            return None;
        }
    }
    let line = text.line(tree.pos(parent));
    if line >= text.line_count() {
        return None;
    }
    let mut insert = Text::number(text.line_start(line + 1)?) - 1;
    let mut moved = true;
    while moved {
        moved = false;
        for group in tree.ids::<CommentGroup>() {
            let start = Text::number(tree.pos(group));
            if start < insert && insert <= Text::number(tree.end(group)) {
                (insert, moved) = (start, true);
            }
        }
    }
    let before = preceding_token(text, insert);
    if before != Token::Ident && before != Token::Period {
        return None;
    }
    let at = text.offset(Text::pos(insert))?;
    let (head, tail) = text.src.split_at_checked(at)?;
    let semicolon: &[u8] = if needs_semicolon(tree, parent) {
        b";"
    } else {
        b""
    };
    Some([head, semicolon, b"{}", tail].concat())
}

/// Whether braces after the head of the `for` statement `parent` need a
/// `;` before them, as in `for i := 0; i < n` with the post statement
/// still to come.
fn needs_semicolon(tree: &Tree, parent: Node) -> bool {
    let Node::Stmt(parent) = parent else {
        return false;
    };
    let Stmt::For(id) = parent.kind() else {
        return false;
    };
    let node = tree.get(id);
    let bad_cond = node
        .cond
        .is_some_and(|cond| matches!(cond.kind(), Expr::Bad(_)));
    let Some(Stmt::Expr(post)) = node.post.map(StmtId::kind) else {
        return false;
    };
    !bad_cond && matches!(tree.get(post).x.kind(), Expr::Bad(_))
}

/// The token before the position `pos`: gopls's `precedingToken`.
fn preceding_token(text: Text<'_>, pos: i64) -> Token {
    let mut scanner = Scanner::new(text.src, Mode::SkipComments);
    let mut last = Token::Illegal;
    loop {
        let lexeme = scanner.scan();
        if lexeme.token == Token::Eof || i64::from(lexeme.pos) + 1 >= pos {
            return last;
        }
        last = lexeme.token;
    }
}

/// A `_` after the `.` of `sel` where the parser made up the name it
/// selects: gopls's `fixDanglingSelector`.
pub fn dangling_selector(tree: &Tree, text: Text<'_>, sel: Id<SelectorExpr>) -> Option<Vec<u8>> {
    let node = tree.get(sel);
    if !is_phantom(text, tree.get(node.sel)) {
        return None;
    }
    let end = tree.end(node.x);
    if !end.is_valid() {
        return None;
    }
    let at = text.offset(end)? + 1;
    if text.src.get(at - 1) != Some(&b'.') {
        return None;
    }
    let (head, tail) = text.src.split_at_checked(at)?;
    Some([head, b"_", tail].concat())
}
