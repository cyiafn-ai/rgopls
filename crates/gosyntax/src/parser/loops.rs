//! `for` statements, with and without a `range` clause.

use super::exprs::{parse_list, parse_rhs};
use super::state::Parser;
use super::stmts::{
    assignment, is_assignment, make_expr, parse_body, parse_simple_stmt, simple_tail,
};
use crate::ast::{BadStmt, BlockStmt, ExprId, ForStmt, Id, Pos, RangeStmt, StmtId};
use crate::token::Token;

/// The `range` clause of a `for` statement, read before its body.
#[derive(Clone, Copy)]
pub struct RangeClause {
    /// Where the iteration variables start in the list under
    /// construction.
    mark: usize,
    tok_pos: Pos,
    tok: Token,
    range_pos: Pos,
    x: ExprId,
}

/// What the header of a `for` statement can start with.
enum ForClause {
    Stmt(StmtId),
    Range(RangeClause),
}

/// Reads the first statement of a `for` header, which may be a `range`
/// clause.
fn parse_for_clause(p: &mut Parser<'_>) -> ForClause {
    if p.tok == Token::Range {
        // `for range x`, without iteration variables.
        let mark = p.exprs.len();
        return ForClause::Range(range_clause(p, mark, Pos::NONE, Token::Illegal));
    }
    let mark = parse_list(p, false);
    if !is_assignment(p.tok) {
        return ForClause::Stmt(simple_tail(p, mark, false));
    }
    let (tok_pos, tok) = (p.pos, p.tok);
    p.next();
    if p.tok == Token::Range && matches!(tok, Token::Define | Token::Assign) {
        ForClause::Range(range_clause(p, mark, tok_pos, tok))
    } else {
        ForClause::Stmt(assignment(p, mark, tok_pos, tok))
    }
}

/// Reads `range x` after the iteration variables from `mark` on.
fn range_clause(p: &mut Parser<'_>, mark: usize, tok_pos: Pos, tok: Token) -> RangeClause {
    let range_pos = p.pos;
    p.next();
    let x = parse_rhs(p);
    RangeClause {
        mark,
        tok_pos,
        tok,
        range_pos,
        x,
    }
}

/// Makes the `for ... range` statement of `clause` and `body`. More than
/// two iteration variables are an error and give a bad statement.
fn range_stmt(
    p: &mut Parser<'_>,
    for_pos: Pos,
    clause: RangeClause,
    body: Id<BlockStmt>,
) -> StmtId {
    let vars = p.exprs.get(clause.mark..).unwrap_or_default();
    let (key, value, extra) = match *vars {
        [] => (None, None, None),
        [key] => (Some(key), None, None),
        [key, value] => (Some(key), Some(value), None),
        [.., last] => (None, None, Some(last)),
    };
    p.exprs.truncate(clause.mark);
    if let Some(last) = extra {
        let pos = p.tree.pos(last);
        p.error_expected(pos, "at most 2 expressions");
        let to = p.tree.end(body);
        return p.stmt(BadStmt { from: for_pos, to });
    }
    p.stmt(RangeStmt {
        for_pos,
        key,
        value,
        tok_pos: clause.tok_pos,
        tok: clause.tok,
        range_pos: clause.range_pos,
        x: clause.x,
        body,
    })
}

/// The three statements of a `for` header.
#[derive(Default)]
struct ForHeader {
    init: Option<StmtId>,
    cond: Option<StmtId>,
    post: Option<StmtId>,
    range: Option<RangeClause>,
}

/// Reads the header of a `for` statement, up to the `{`.
fn parse_for_header(p: &mut Parser<'_>) -> ForHeader {
    let mut header = ForHeader::default();
    if p.tok == Token::Lbrace {
        return header;
    }
    let outer = p.expr_lev;
    p.expr_lev = -1;
    if p.tok != Token::Semicolon {
        match parse_for_clause(p) {
            ForClause::Stmt(stmt) => header.cond = Some(stmt),
            ForClause::Range(clause) => header.range = Some(clause),
        }
    }
    if header.range.is_none() && p.tok == Token::Semicolon {
        p.next();
        header.init = header.cond.take();
        if p.tok != Token::Semicolon {
            header.cond = Some(parse_simple_stmt(p, false));
        }
        p.expect_semi();
        if p.tok != Token::Lbrace {
            header.post = Some(parse_simple_stmt(p, false));
        }
    }
    p.expr_lev = outer;
    header
}

/// Reads a `for` statement.
pub fn parse_for_stmt(p: &mut Parser<'_>) -> StmtId {
    let for_pos = p.expect(Token::For);
    let header = parse_for_header(p);
    let body = parse_body(p);
    p.expect_semi();
    if let Some(clause) = header.range {
        return range_stmt(p, for_pos, clause, body);
    }
    let cond = make_expr(p, header.cond, "boolean or range expression");
    p.stmt(ForStmt {
        for_pos,
        init: header.init,
        cond,
        post: header.post,
        body,
    })
}
