//! The statements with a block: `if`, `switch`, `select`, `for` and
//! their clauses.

use gosyntax::ast::{
    CaseClause, CommClause, Expr, ExprId, ForStmt, IfStmt, Node, RangeStmt, SelectStmt, Stmt,
    StmtId, SwitchStmt, Tree, TypeSwitchStmt, children, unparen,
};
use gosyntax::token::Token;

use super::Printer;
use super::comments::comment_before;
use super::exprs::expr;
use super::items::{set_pos, space, token};
use super::lists::{Around, ListMode, expr_list};
use super::space::Space;
use super::stmts::{Body, block, stmt, stmt_list};

/// Go's `isTypeName`: whether `x` is a name, or a name with a package
/// before it.
fn is_type_name(tree: &Tree, x: ExprId) -> bool {
    let mut x = x;
    while let Expr::Selector(selector) = x.kind() {
        x = tree.get(selector).x;
    }
    matches!(x.kind(), Expr::Ident(_))
}

/// Whether `x` has a composite literal in it whose type is a name and
/// which no parentheses inside `x` are around: before the block of a
/// statement, its brace would read as the start of the block.
fn has_bare_literal(tree: &Tree, x: ExprId) -> bool {
    // A walk like Go's `ast.Inspect`, in any order.
    let mut todo: Vec<Node> = vec![x.into()];
    while let Some(node) = todo.pop() {
        let kind = if let Node::Expr(x) = node {
            Some(x.kind())
        } else {
            None
        };
        if let Some(Expr::CompositeLit(lit)) = kind {
            if tree.get(lit).ty.is_some_and(|ty| is_type_name(tree, ty)) {
                return true;
            }
        } else if !matches!(kind, Some(Expr::Paren(_))) {
            children(tree, node, &mut todo);
        }
    }
    false
}

/// Go's `stripParens`: `x` without the parentheses around it that the
/// header of a statement does not need.
fn strip_parens(tree: &Tree, x: ExprId) -> ExprId {
    let mut x = x;
    while let Expr::Paren(paren) = x.kind() {
        let inner = tree.get(paren).x;
        if has_bare_literal(tree, inner) {
            break;
        }
        x = inner;
    }
    x
}

/// Go's `controlClause`: what is between the keyword of an `if`,
/// `switch` or `for` statement (`is_for`) and its block.
fn control_clause(
    p: &mut Printer<'_>,
    is_for: bool,
    init: Option<StmtId>,
    cond: Option<ExprId>,
    post: Option<StmtId>,
) {
    let tree = p.source.tree;
    space(p, Space::Blank);
    let mut needs_blank = false;
    let semicolons = init.is_some() || post.is_some();
    if let Some(init) = init {
        stmt(p, init, false);
    }
    if semicolons {
        // The semicolons separate nothing here: all are printed.
        token(p, Token::Semicolon);
        space(p, Space::Blank);
    }
    if let Some(cond) = cond {
        expr(p, strip_parens(tree, cond));
        needs_blank = true;
    }
    if semicolons && is_for {
        token(p, Token::Semicolon);
        space(p, Space::Blank);
        needs_blank = post.is_some();
        if let Some(post) = post {
            stmt(p, post, false);
        }
    }
    if needs_blank {
        space(p, Space::Blank);
    }
}

/// Go's `isCompositeLitLike`: whether `x` is a composite literal or the
/// address of one, whatever parentheses are around them.
fn is_composite_lit_like(tree: &Tree, x: ExprId) -> bool {
    let mut x = unparen(tree, x);
    if let Expr::Unary(unary) = x.kind() {
        let unary = tree.get(unary);
        if unary.op != Token::And {
            return false;
        }
        x = unparen(tree, unary.x);
    }
    matches!(x.kind(), Expr::CompositeLit(_))
}

/// Go's `indentList`: whether the results of a `return` look better with
/// all lines after the first indented: when an element starts on a line
/// after the one that the element before it ends on, or more than one
/// element that is no composite literal has several lines.
pub fn indent_list(p: &Printer<'_>, list: &[ExprId]) -> bool {
    let tree = p.source.tree;
    let (Some(&first), Some(&back), true) = (list.first(), list.last(), list.len() >= 2) else {
        return false;
    };
    // In a tree with syntax errors the last result can end before the
    // first one starts.
    let mut line = p.line_for(tree.pos(first));
    if line == 0 || line >= p.line_for(tree.end(back)) {
        return false;
    }
    let mut multi_line = 0;
    for &x in list {
        let begin = p.line_for(tree.pos(x));
        let end = p.line_for(tree.end(x));
        if line < begin {
            return true;
        }
        if begin < end && !is_composite_lit_like(tree, x) {
            multi_line += 1;
        }
        line = end;
    }
    multi_line > 1
}

pub fn if_stmt(p: &mut Printer<'_>, s: IfStmt, next_is_rbrace: bool) {
    let tree = p.source.tree;
    token(p, Token::If);
    control_clause(p, false, s.init, Some(s.cond), None);
    block(p, tree.get(s.body), Body::Indented);
    let Some(els) = s.els else {
        return;
    };
    space(p, Space::Blank);
    token(p, Token::Else);
    space(p, Space::Blank);
    if matches!(els.kind(), Stmt::Block(_) | Stmt::If(_)) {
        stmt(p, els, next_is_rbrace);
        return;
    }
    // What the parser makes of an `else` without a block: braces around
    // it keep the output free of new errors.
    token(p, Token::Lbrace);
    space(p, Space::Indent);
    space(p, Space::Formfeed);
    stmt(p, els, true);
    space(p, Space::Unindent);
    space(p, Space::Formfeed);
    token(p, Token::Rbrace);
}

pub fn case_clause(p: &mut Printer<'_>, s: CaseClause, next_is_rbrace: bool) {
    let tree = p.source.tree;
    let list = tree.list(s.list);
    if list.is_empty() {
        token(p, Token::Default);
    } else {
        token(p, Token::Case);
        space(p, Space::Blank);
        let around = Around {
            prev: s.case_pos,
            next: s.colon,
        };
        expr_list(p, list, 1, ListMode::default(), around);
    }
    set_pos(p, s.colon);
    token(p, Token::Colon);
    stmt_list(p, tree.list(s.body), Body::Indented, next_is_rbrace);
}

pub fn switch_stmt(p: &mut Printer<'_>, s: SwitchStmt) {
    token(p, Token::Switch);
    control_clause(p, false, s.init, s.tag, None);
    block(p, p.source.tree.get(s.body), Body::Clauses);
}

pub fn type_switch_stmt(p: &mut Printer<'_>, s: TypeSwitchStmt) {
    token(p, Token::Switch);
    if let Some(init) = s.init {
        space(p, Space::Blank);
        stmt(p, init, false);
        token(p, Token::Semicolon);
    }
    space(p, Space::Blank);
    stmt(p, s.assign, false);
    space(p, Space::Blank);
    block(p, p.source.tree.get(s.body), Body::Clauses);
}

pub fn comm_clause(p: &mut Printer<'_>, s: CommClause, next_is_rbrace: bool) {
    if let Some(comm) = s.comm {
        token(p, Token::Case);
        space(p, Space::Blank);
        stmt(p, comm, false);
    } else {
        token(p, Token::Default);
    }
    set_pos(p, s.colon);
    token(p, Token::Colon);
    stmt_list(
        p,
        p.source.tree.list(s.body),
        Body::Indented,
        next_is_rbrace,
    );
}

pub fn select_stmt(p: &mut Printer<'_>, s: SelectStmt) {
    token(p, Token::Select);
    space(p, Space::Blank);
    let body = p.source.tree.get(s.body);
    if body.list.is_empty() && !comment_before(p, p.pos_for(body.rbrace)) {
        // An empty select statement without comments is one line.
        set_pos(p, body.lbrace);
        token(p, Token::Lbrace);
        set_pos(p, body.rbrace);
        token(p, Token::Rbrace);
    } else {
        block(p, body, Body::Clauses);
    }
}

pub fn for_stmt(p: &mut Printer<'_>, s: ForStmt) {
    token(p, Token::For);
    control_clause(p, true, s.init, s.cond, s.post);
    block(p, p.source.tree.get(s.body), Body::Indented);
}

pub fn range_stmt(p: &mut Printer<'_>, s: RangeStmt) {
    let tree = p.source.tree;
    token(p, Token::For);
    space(p, Space::Blank);
    if let Some(key) = s.key {
        expr(p, key);
        if let Some(value) = s.value {
            // The comma is where the value after it is: comments go
            // before it.
            set_pos(p, tree.pos(value));
            token(p, Token::Comma);
            space(p, Space::Blank);
            expr(p, value);
        }
        space(p, Space::Blank);
        set_pos(p, s.tok_pos);
        token(p, s.tok);
        space(p, Space::Blank);
    }
    token(p, Token::Range);
    space(p, Space::Blank);
    expr(p, strip_parens(tree, s.x));
    space(p, Space::Blank);
    block(p, tree.get(s.body), Body::Indented);
}
