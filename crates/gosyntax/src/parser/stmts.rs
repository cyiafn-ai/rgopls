//! Statements.

use super::decls::parse_decl;
use super::exprs::{parse_list, parse_rhs};
use super::loops::parse_for_stmt;
use super::sets::stmt_start;
use super::state::{Parser, commit};
use super::switches::{parse_select_stmt, parse_switch_stmt};
use super::types::parse_ident;
use crate::ast::{
    AssignStmt, BadExpr, BadStmt, BlockStmt, BranchStmt, CallExpr, DeclStmt, DeferStmt, EmptyStmt,
    Expr, ExprId, ExprStmt, GoStmt, Id, IfStmt, IncDecStmt, LabeledStmt, Pos, ReturnStmt, SendStmt,
    Stmt, StmtId, unparen,
};
use crate::token::Token;

/// Reads statements up to the end of their block or clause, onto the
/// list under construction.
pub fn parse_stmt_list(p: &mut Parser<'_>) -> usize {
    let mark = p.stmts.len();
    while !matches!(
        p.tok,
        Token::Case | Token::Default | Token::Rbrace | Token::Eof
    ) {
        let stmt = parse_stmt(p);
        p.stmts.push(stmt);
    }
    mark
}

/// Reads a block in braces: a function body or a block statement. The
/// position of a missing `}` is none.
pub fn parse_body(p: &mut Parser<'_>) -> Id<BlockStmt> {
    let lbrace = p.expect(Token::Lbrace);
    let mark = parse_stmt_list(p);
    let rbrace = p.expect_or_none(Token::Rbrace);
    let list = commit(&mut p.tree, &mut p.stmts, mark);
    p.tree.push(BlockStmt {
        lbrace,
        list,
        rbrace,
    })
}

/// Whether `tok` is an assignment operator or `:=`.
pub fn is_assignment(tok: Token) -> bool {
    (Token::AddAssign..=Token::AndNotAssign).contains(&tok)
        || matches!(tok, Token::Define | Token::Assign)
}

/// Makes the assignment of the list read after its operator to the
/// expressions from `mark` on.
pub fn assignment(p: &mut Parser<'_>, mark: usize, tok_pos: Pos, tok: Token) -> StmtId {
    let rhs_mark = parse_list(p, true);
    let rhs = commit(&mut p.tree, &mut p.exprs, rhs_mark);
    let lhs = commit(&mut p.tree, &mut p.exprs, mark);
    p.stmt(AssignStmt {
        lhs,
        tok_pos,
        tok,
        rhs,
    })
}

/// Makes the statement of the expressions from `mark` on, which no
/// assignment operator follows: a labeled statement, a send, an increment
/// or the expression itself.
pub fn simple_tail(p: &mut Parser<'_>, mark: usize, label_ok: bool) -> StmtId {
    let Some(x) = p.exprs.get(mark).copied() else {
        return p.stmt(BadStmt::default());
    };
    if p.exprs.len() - mark > 1 {
        let pos = p.tree.pos(x);
        p.error_expected(pos, "1 expression");
    }
    p.exprs.truncate(mark);
    if p.tok == Token::Colon {
        return labeled_stmt(p, x, label_ok);
    }
    if p.tok == Token::Arrow {
        let arrow = p.pos;
        p.next();
        let value = parse_rhs(p);
        let chan = x;
        return p.stmt(SendStmt { chan, arrow, value });
    }
    if matches!(p.tok, Token::Inc | Token::Dec) {
        let (tok_pos, tok) = (p.pos, p.tok);
        p.next();
        return p.stmt(IncDecStmt { x, tok_pos, tok });
    }
    p.stmt(ExprStmt { x })
}

/// Reads the statement that the label `x` and the `:` at the current
/// token start. Where no label may be, or `x` is no name, that is an
/// error and a bad statement.
fn labeled_stmt(p: &mut Parser<'_>, x: ExprId, label_ok: bool) -> StmtId {
    let colon = p.pos;
    p.next();
    if label_ok && let Expr::Ident(label) = x.kind() {
        let stmt = parse_stmt(p);
        return p.stmt(LabeledStmt { label, colon, stmt });
    }
    // The mistake may be a token between the label and the colon, so the
    // colon is where the error is.
    p.error(colon, "illegal label declaration");
    let from = p.tree.pos(x);
    let to = colon.plus(1);
    p.stmt(BadStmt { from, to })
}

/// Reads a simple statement. `label_ok` says whether it may be a labeled
/// statement.
pub fn parse_simple_stmt(p: &mut Parser<'_>, label_ok: bool) -> StmtId {
    let mark = parse_list(p, false);
    if is_assignment(p.tok) {
        let (tok_pos, tok) = (p.pos, p.tok);
        p.next();
        return assignment(p, mark, tok_pos, tok);
    }
    simple_tail(p, mark, label_ok)
}

/// Reads the call of a `go` or `defer` statement, named by `keyword`.
/// Anything else is an error and gives no call.
fn parse_call_expr(p: &mut Parser<'_>, keyword: &str) -> Option<Id<CallExpr>> {
    // The operand could be a conversion: `(some type)(x)`.
    let mut x = parse_rhs(p);
    let inner = unparen(&p.tree, x);
    if inner != x {
        let pos = p.tree.pos(x);
        p.error(
            pos,
            format!("expression in {keyword} must not be parenthesized"),
        );
        x = inner;
    }
    if let Expr::Call(call) = x.kind() {
        return Some(call);
    }
    if !matches!(x.kind(), Expr::Bad(_)) {
        // Only report an error if the expression is not bad already.
        let end = p.tree.end(x);
        p.error(
            end,
            format!("expression in {keyword} must be function call"),
        );
    }
    None
}

/// Reads a `go` or a `defer` statement.
fn parse_go_or_defer(p: &mut Parser<'_>) -> StmtId {
    let keyword = p.tok;
    let pos = p.expect(keyword);
    let call = parse_call_expr(p, keyword.as_str());
    p.expect_semi();
    let Some(call) = call else {
        let width = u32::try_from(keyword.as_str().len()).unwrap_or(0);
        return p.stmt(BadStmt {
            from: pos,
            to: pos.plus(width),
        });
    };
    if keyword == Token::Go {
        p.stmt(GoStmt { go_pos: pos, call })
    } else {
        let defer_pos = pos;
        p.stmt(DeferStmt { defer_pos, call })
    }
}

/// Reads a `return` statement.
fn parse_return_stmt(p: &mut Parser<'_>) -> StmtId {
    let return_pos = p.pos;
    p.expect(Token::Return);
    let mark = if matches!(p.tok, Token::Semicolon | Token::Rbrace) {
        p.exprs.len()
    } else {
        parse_list(p, true)
    };
    p.expect_semi();
    let results = commit(&mut p.tree, &mut p.exprs, mark);
    p.stmt(ReturnStmt {
        return_pos,
        results,
    })
}

/// Reads a `break`, `continue`, `goto` or `fallthrough` statement.
fn parse_branch_stmt(p: &mut Parser<'_>, tok: Token) -> StmtId {
    let tok_pos = p.expect(tok);
    let labeled = matches!(tok, Token::Continue | Token::Break) && p.tok == Token::Ident;
    let label = (tok == Token::Goto || labeled).then(|| parse_ident(p));
    p.expect_semi();
    p.stmt(BranchStmt {
        tok_pos,
        tok,
        label,
    })
}

/// The expression of the statement `stmt` in the header of a control
/// clause. Any other statement there is an error that says `want` was
/// expected.
pub fn make_expr(p: &mut Parser<'_>, stmt: Option<StmtId>, want: &str) -> Option<ExprId> {
    let stmt = stmt?;
    if let Stmt::Expr(expr) = stmt.kind() {
        return Some(p.tree.get(expr).x);
    }
    let found = if matches!(stmt.kind(), Stmt::Assign(_)) {
        "assignment"
    } else {
        "simple statement"
    };
    let (from, to) = (p.tree.pos(stmt), p.tree.end(stmt));
    p.error(
        from,
        format!("expected {want}, found {found} (missing parentheses around composite literal?)"),
    );
    Some(p.expr(BadExpr { from, to }))
}

/// The `;` between the parts of an `if` header, if the source has one.
#[derive(Clone, Copy)]
struct Semi {
    pos: Pos,
    newline: bool,
}

/// Reads the statement and the condition of an `if` header.
fn parse_if_header(p: &mut Parser<'_>) -> (Option<StmtId>, ExprId) {
    if p.tok == Token::Lbrace {
        p.error(p.pos, "missing condition in if statement");
        return (None, p.bad_expr(p.pos));
    }
    let outer = p.expr_lev;
    p.expr_lev = -1;
    let mut init = (p.tok != Token::Semicolon).then(|| {
        // Accept a `var` declaration here, for a better error.
        if p.tok == Token::Var {
            p.next();
            p.error(p.pos, "var declaration not allowed in if initializer");
        }
        parse_simple_stmt(p, false)
    });
    let mut semi = None;
    let cond_stmt = if p.tok == Token::Lbrace {
        init.take()
    } else {
        if p.tok == Token::Semicolon {
            let newline = p.at_newline();
            semi = Some(Semi {
                pos: p.pos,
                newline,
            });
            p.next();
        } else {
            p.expect(Token::Semicolon);
        }
        (p.tok != Token::Lbrace).then(|| parse_simple_stmt(p, false))
    };
    let cond = if_condition(p, cond_stmt, semi);
    p.expr_lev = outer;
    (init, cond)
}

/// The condition of an `if` statement from the statement read for it.
/// Without one, the condition is a bad expression at the current token.
fn if_condition(p: &mut Parser<'_>, cond_stmt: Option<StmtId>, semi: Option<Semi>) -> ExprId {
    if cond_stmt.is_none()
        && let Some(semi) = semi
    {
        let message = if semi.newline {
            "unexpected newline, expecting { after if clause"
        } else {
            "missing condition in if statement"
        };
        p.error(semi.pos, message);
    }
    let cond = make_expr(p, cond_stmt, "boolean expression");
    cond.unwrap_or_else(|| p.bad_expr(p.pos))
}

/// Reads a block and the semicolon after it.
fn parse_block_stmt(p: &mut Parser<'_>) -> StmtId {
    let block = parse_body(p).into();
    p.expect_semi();
    block
}

/// Reads what follows `else`: another `if` statement or a block.
fn parse_else(p: &mut Parser<'_>) -> StmtId {
    if p.tok == Token::If {
        parse_if_stmt(p)
    } else if p.tok == Token::Lbrace {
        parse_block_stmt(p)
    } else {
        p.error_expected(p.pos, "if statement or block");
        let (from, to) = (p.pos, p.pos);
        p.stmt(BadStmt { from, to })
    }
}

/// Reads an `if` statement.
pub fn parse_if_stmt(p: &mut Parser<'_>) -> StmtId {
    p.enter();
    let if_pos = p.expect(Token::If);
    let (init, cond) = parse_if_header(p);
    let body = parse_body(p);
    let els = if p.tok == Token::Else {
        p.next();
        Some(parse_else(p))
    } else {
        p.expect_semi();
        None
    };
    p.leave();
    p.stmt(IfStmt {
        if_pos,
        init,
        cond,
        body,
        els,
    })
}

/// Reads a statement that starts with an expression, and its semicolon
/// unless it is a labeled statement, which ends with its own statement.
fn parse_simple_and_semi(p: &mut Parser<'_>) -> StmtId {
    let stmt = parse_simple_stmt(p, true);
    if !matches!(stmt.kind(), Stmt::Labeled(_)) {
        p.expect_semi();
    }
    stmt
}

/// Whether an expression can start with `tok`: an operand, a composite
/// type or a unary operator.
fn starts_expr(tok: Token) -> bool {
    use Token as T;
    tok.is_literal()
        || matches!(
            tok,
            T::Func | T::Lparen | T::Lbrack | T::Struct | T::Map | T::Chan | T::Interface
        )
        || matches!(
            tok,
            T::Add | T::Sub | T::Mul | T::And | T::Xor | T::Arrow | T::Not
        )
}

/// Reads a statement that starts with a keyword or a brace, or reports
/// that no statement starts here.
fn parse_other_stmt(p: &mut Parser<'_>) -> StmtId {
    use Token as T;
    let tok = p.tok;
    if matches!(tok, T::Go | T::Defer) {
        parse_go_or_defer(p)
    } else if tok == T::Return {
        parse_return_stmt(p)
    } else if matches!(tok, T::Break | T::Continue | T::Goto | T::Fallthrough) {
        parse_branch_stmt(p, tok)
    } else if tok == T::Lbrace {
        parse_block_stmt(p)
    } else if tok == T::If {
        parse_if_stmt(p)
    } else if tok == T::Switch {
        parse_switch_stmt(p)
    } else if tok == T::Select {
        parse_select_stmt(p)
    } else if tok == T::For {
        parse_for_stmt(p)
    } else {
        let from = p.pos;
        p.error_expected(from, "statement");
        p.advance(stmt_start);
        let to = p.pos;
        p.stmt(BadStmt { from, to })
    }
}

/// Reads an empty statement, which the grammar does not need. At a `;`
/// the scanner returned a semicolon where there was no statement to end.
/// At a `}` the semicolon before it was left out.
fn parse_empty_stmt(p: &mut Parser<'_>) -> StmtId {
    let semicolon = p.pos;
    let implicit = p.tok == Token::Rbrace || p.at_newline();
    if p.tok == Token::Semicolon {
        p.next();
    }
    p.stmt(EmptyStmt {
        semicolon,
        implicit,
    })
}

/// Reads a statement.
pub fn parse_stmt(p: &mut Parser<'_>) -> StmtId {
    p.enter();
    let tok = p.tok;
    let stmt = if matches!(tok, Token::Const | Token::Type | Token::Var) {
        let decl = parse_decl(p, stmt_start);
        p.stmt(DeclStmt { decl })
    } else if matches!(tok, Token::Semicolon | Token::Rbrace) {
        parse_empty_stmt(p)
    } else if starts_expr(tok) {
        parse_simple_and_semi(p)
    } else {
        parse_other_stmt(p)
    };
    p.leave();
    stmt
}
