//! `switch` and `select` statements.

use super::exprs::{parse_list, parse_rhs};
use super::state::{Parser, commit};
use super::stmts::{make_expr, parse_simple_stmt, parse_stmt_list};
use crate::ast::{
    AssignStmt, BlockStmt, CaseClause, CommClause, Expr, ExprId, ExprStmt, Id, Pos, SelectStmt,
    SendStmt, Stmt, StmtId, SwitchStmt, TypeSwitchStmt,
};
use crate::token::Token;

/// Reads the `:` and the statements of a clause.
fn parse_clause_body(p: &mut Parser<'_>) -> (Pos, crate::ast::List<StmtId>) {
    let colon = p.expect(Token::Colon);
    let mark = parse_stmt_list(p);
    (colon, commit(&mut p.tree, &mut p.stmts, mark))
}

/// Reads a `case` or `default` clause of a switch.
fn parse_case_clause(p: &mut Parser<'_>) -> StmtId {
    let case_pos = p.pos;
    let mark = if p.tok == Token::Case {
        p.next();
        parse_list(p, true)
    } else {
        p.expect(Token::Default);
        p.exprs.len()
    };
    let list = commit(&mut p.tree, &mut p.exprs, mark);
    let (colon, body) = parse_clause_body(p);
    p.stmt(CaseClause {
        case_pos,
        list,
        colon,
        body,
    })
}

/// Whether `x` is `y.(type)`.
fn is_type_switch_assert(p: &Parser<'_>, x: ExprId) -> bool {
    if let Expr::TypeAssert(assert) = x.kind() {
        p.tree.get(assert).ty.is_none()
    } else {
        false
    }
}

/// Whether `stmt` is the guard of a type switch: `y.(type)` or
/// `v := y.(type)`. With `=` it still is, and an error.
fn is_type_switch_guard(p: &mut Parser<'_>, stmt: Option<StmtId>) -> bool {
    match stmt.map(StmtId::kind) {
        Some(Stmt::Expr(expr)) => is_type_switch_assert(p, p.tree.get(expr).x),
        Some(Stmt::Assign(assign)) => {
            let assign = p.tree.get(assign);
            let &[rhs] = p.tree.list(assign.rhs) else {
                return false;
            };
            if assign.lhs.len() != 1 || !is_type_switch_assert(p, rhs) {
                return false;
            }
            if assign.tok == Token::Assign {
                // Permit `v = y.(type)` but complain.
                p.error(assign.tok_pos, "expected ':=', found '='");
            }
            matches!(assign.tok, Token::Assign | Token::Define)
        }
        _ => false,
    }
}

/// Reads the statement and the tag or guard of a `switch` header.
fn parse_switch_header(p: &mut Parser<'_>) -> (Option<StmtId>, Option<StmtId>) {
    if p.tok == Token::Lbrace {
        return (None, None);
    }
    let outer = p.expr_lev;
    p.expr_lev = -1;
    let mut init = None;
    let mut tag = (p.tok != Token::Semicolon).then(|| parse_simple_stmt(p, false));
    if p.tok == Token::Semicolon {
        p.next();
        init = tag.take();
        if p.tok != Token::Lbrace {
            tag = Some(parse_simple_stmt(p, false));
        }
    }
    p.expr_lev = outer;
    (init, tag)
}

/// Reads the clauses of a `switch` or `select` statement, each with
/// `clause`, and the semicolon after the closing brace.
fn parse_clauses(p: &mut Parser<'_>, clause: fn(&mut Parser<'_>) -> StmtId) -> Id<BlockStmt> {
    let lbrace = p.expect(Token::Lbrace);
    let mark = p.stmts.len();
    while matches!(p.tok, Token::Case | Token::Default) {
        let stmt = clause(p);
        p.stmts.push(stmt);
    }
    let rbrace = p.expect(Token::Rbrace);
    p.expect_semi();
    let list = commit(&mut p.tree, &mut p.stmts, mark);
    p.tree.push(BlockStmt {
        lbrace,
        list,
        rbrace,
    })
}

/// Reads an expression switch or a type switch.
pub fn parse_switch_stmt(p: &mut Parser<'_>) -> StmtId {
    let switch_pos = p.expect(Token::Switch);
    let (init, tag) = parse_switch_header(p);
    let guard = tag.filter(|_| is_type_switch_guard(p, tag));
    let body = parse_clauses(p, parse_case_clause);
    if let Some(assign) = guard {
        return p.stmt(TypeSwitchStmt {
            switch_pos,
            init,
            assign,
            body,
        });
    }
    let tag = make_expr(p, tag, "switch expression");
    p.stmt(SwitchStmt {
        switch_pos,
        init,
        tag,
        body,
    })
}

/// Reports that the list from `mark` on, which starts with `first`, holds
/// more than `most` expressions.
fn check_count(p: &mut Parser<'_>, mark: usize, most: usize, what: &str) {
    if p.exprs.len() - mark > most
        && let Some(&first) = p.exprs.get(mark)
    {
        let pos = p.tree.pos(first);
        p.error_expected(pos, what);
    }
}

/// Reads the send or receive statement of a `case` in a `select`.
fn parse_comm(p: &mut Parser<'_>) -> Option<StmtId> {
    let mark = parse_list(p, false);
    let first = p.exprs.get(mark).copied()?;
    let tok = p.tok;
    if matches!(tok, Token::Assign | Token::Define) {
        // A receive with an assignment goes on with two expressions.
        check_count(p, mark, 2, "1 or 2 expressions");
        p.exprs.truncate(mark + 2);
        let tok_pos = p.pos;
        p.next();
        let value = parse_rhs(p);
        let lhs = commit(&mut p.tree, &mut p.exprs, mark);
        let rhs = p.tree.push_list(&[value]);
        return Some(p.stmt(AssignStmt {
            lhs,
            tok_pos,
            tok,
            rhs,
        }));
    }
    // A send or a single receive goes on with the first expression.
    check_count(p, mark, 1, "1 expression");
    p.exprs.truncate(mark);
    if tok != Token::Arrow {
        return Some(p.stmt(ExprStmt { x: first }));
    }
    let arrow = p.pos;
    p.next();
    let value = parse_rhs(p);
    let chan = first;
    Some(p.stmt(SendStmt { chan, arrow, value }))
}

/// Reads a `case` or `default` clause of a `select`.
fn parse_comm_clause(p: &mut Parser<'_>) -> StmtId {
    let case_pos = p.pos;
    let comm = if p.tok == Token::Case {
        p.next();
        parse_comm(p)
    } else {
        p.expect(Token::Default);
        None
    };
    let (colon, body) = parse_clause_body(p);
    p.stmt(CommClause {
        case_pos,
        comm,
        colon,
        body,
    })
}

/// Reads a `select` statement.
pub fn parse_select_stmt(p: &mut Parser<'_>) -> StmtId {
    let select_pos = p.expect(Token::Select);
    let body = parse_clauses(p, parse_comm_clause);
    p.stmt(SelectStmt { select_pos, body })
}
