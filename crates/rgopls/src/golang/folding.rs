//! The folding ranges of a Go file: gopls's `golang.FoldingRange`.

use gosyntax::ast::{CommentGroup, Decl, Expr, Id, Node, Pos, Stmt, Tree, children};
use gosyntax::token::Token;
use protocol::Range;

use super::File;

/// What a folding range holds, which an editor may fold by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Code. gopls names no kind for it.
    Region,
    /// The lines of a comment after its first.
    Comment,
    /// The import specs of a declaration in parentheses.
    Imports,
}

/// A part of the text that an editor can fold away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    /// The text that goes away.
    pub range: Range,
    /// What it holds.
    pub kind: Kind,
}

/// The folding ranges of `file` in the order gopls answers them in.
///
/// An editor that folds whole lines only gets ranges for those when
/// `line_only` is set. A file with a syntax error has none, as in
/// gopls, which cannot tell where its blocks end.
#[must_use]
pub fn ranges(file: &File<'_>, line_only: bool) -> Vec<Fold> {
    if file.broken() {
        return Vec::new();
    }
    let tree = file.tree();
    let comments = tree.ids::<CommentGroup>();
    let mut folds: Vec<Fold> = comments
        .filter_map(|group| of_comments(file, group))
        .collect();
    // gopls walks the tree in the order of Go's `ast.Inspect`. The
    // order shows where two ranges start at one place: the sort leaves
    // them as it met them, or not, as Go's sort does.
    let (mut next, mut inner) = (vec![Node::File], Vec::new());
    while let Some(node) = next.pop() {
        let span = of_node(file, node, line_only);
        folds.extend(span.and_then(|span| span.placed(file, line_only)));
        children(tree, node, &mut inner);
        while let Some(last) = inner.pop() {
            next.push(last);
        }
    }
    gosort::sort_by_key(&mut folds, |fold| fold.range.start);
    folds
}

/// The range of a group of comments on more than one line: from the
/// end of the first line of its first comment to the end of the group.
fn of_comments(file: &File<'_>, group: Id<CommentGroup>) -> Option<Fold> {
    let tree = file.tree();
    // The end is Go's: before as many bytes as the last comment has
    // carriage returns, which Go takes out of its text.
    let (from, to) = (tree.pos(group), tree.end(group));
    if file.line(from) == file.line(to) {
        return None;
    }
    // gopls counts the first line in the text of the first comment,
    // which has no carriage returns, and adds that to the place of the
    // comment in the file, which may have some.
    let first = tree.get(tree.get(group).list.id(0));
    let text = first.text(file.src());
    let line = text.split(|&byte| byte == b'\n').next().unwrap_or_default();
    let start = from.plus(u32::try_from(line.len()).unwrap_or(u32::MAX));
    let range = file.range(start, to)?;
    let kind = Kind::Comment;
    Some(Fold { range, kind })
}

/// What a node of the tree folds: from `start` up to `end`.
#[derive(Clone, Copy)]
struct Span {
    start: Pos,
    end: Pos,
    kind: Kind,
}

impl Span {
    /// The text between `brackets`. With `line_only` it ends where the
    /// line before the closing bracket ends, so that the line of that
    /// bracket stays in view. That is before the start when both
    /// brackets are on one line, and [`Self::placed`] finds no range
    /// then.
    fn between(file: &File<'_>, brackets: Brackets, line_only: bool) -> Option<Self> {
        let Brackets { open, close, kind } = brackets;
        let end = if line_only {
            file.line_start(file.line(close))?.minus(1)
        } else {
            close
        };
        let start = open.plus(1);
        Some(Self { start, end, kind })
    }

    /// The text from `start` up to `end`.
    const fn plain(start: Pos, end: Pos) -> Self {
        let kind = Kind::Region;
        Self { start, end, kind }
    }

    /// The range of the span, unless it is empty, or on one line for
    /// an editor that folds whole lines only.
    fn placed(self, file: &File<'_>, line_only: bool) -> Option<Fold> {
        let Self { start, end, kind } = self;
        if start == end || (line_only && file.line(start) == file.line(end)) {
            return None;
        }
        // No range: a declaration without parentheses has no places
        // for them, and brackets on one line end before they start for
        // an editor that folds whole lines only.
        let range = file.range(start, end)?;
        Some(Fold { range, kind })
    }
}

/// The two brackets of a node that folds what is between them.
#[derive(Clone, Copy)]
struct Brackets {
    open: Pos,
    close: Pos,
    kind: Kind,
}

impl Brackets {
    /// The brackets of `node`: of a block, a call, a composite
    /// literal, a field list or a declaration in parentheses.
    fn of(tree: &Tree, node: Node) -> Option<Self> {
        let code = |open, close| {
            let kind = Kind::Region;
            Some(Self { open, close, kind })
        };
        if let Node::FieldList(id) = node {
            return code(tree.get(id).opening, tree.get(id).closing);
        }
        if let Node::Stmt(stmt) = node
            && let Stmt::Block(id) = stmt.kind()
        {
            return code(tree.get(id).lbrace, tree.get(id).rbrace);
        }
        if let Node::Decl(decl) = node
            && let Decl::Gen(id) = decl.kind()
        {
            let decl = tree.get(id);
            let (open, close) = (decl.lparen, decl.rparen);
            let imports = decl.tok == Token::Import;
            let kind = if imports { Kind::Imports } else { Kind::Region };
            return Some(Self { open, close, kind });
        }
        let Node::Expr(expr) = node else {
            return None;
        };
        if let Expr::Call(id) = expr.kind() {
            return code(tree.get(id).lparen, tree.get(id).rparen);
        }
        if let Expr::CompositeLit(id) = expr.kind() {
            return code(tree.get(id).lbrace, tree.get(id).rbrace);
        }
        None
    }
}

/// What `node` folds, if it is of a kind that folds.
fn of_node(file: &File<'_>, node: Node, line_only: bool) -> Option<Span> {
    let tree = file.tree();
    if let Some(brackets) = Brackets::of(tree, node) {
        return Span::between(file, brackets, line_only);
    }
    // The statements of a clause of a `switch` or a `select`: what
    // follows its colon.
    let after = |colon: Pos| Some(Span::plain(colon.plus(1), tree.end(node)));
    if let Node::Stmt(stmt) = node
        && let Stmt::Case(id) = stmt.kind()
    {
        return after(tree.get(id).colon);
    }
    if let Node::Stmt(stmt) = node
        && let Stmt::Comm(id) = stmt.kind()
    {
        return after(tree.get(id).colon);
    }
    if let Node::Expr(expr) = node
        && let Expr::BasicLit(id) = expr.kind()
    {
        // Only a raw string starts with this quote.
        let literal = tree.get(id);
        let raw = file.src().get(literal.pos.offset()) == Some(&b'`');
        return raw.then(|| Span::plain(literal.pos, literal.end));
    }
    None
}
