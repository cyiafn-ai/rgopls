//! Statements: Go's `stmt`, `stmtList` and `block`.

use gosyntax::ast::{
    AssignStmt, BlockStmt, BranchStmt, ExprId, IncDecStmt, LabeledStmt, ReturnStmt, SendStmt, Stmt,
    StmtId,
};
use gosyntax::token::Token;

use super::control::{
    case_clause, comm_clause, for_stmt, if_stmt, indent_list, range_stmt, select_stmt, switch_stmt,
    type_switch_stmt,
};
use super::decls::decl;
use super::exprs::{expr, expr0};
use super::items::{set_pos, space, text, token};
use super::lists::{Around, ListMode, expr_list, linebreak};
use super::space::Space;
use super::{LineMark, Printer};

/// What the statements of a list are to the braces around them. Go
/// passes a number of indentations, which is never more than one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Statements, indented by one step.
    Indented,
    /// The clauses of a switch or a select: not indented, and each one
    /// starts a new section.
    Clauses,
}

/// Go's `stmtList`: the statements `list`, each on a line of its own,
/// with one blank line where the source has blank lines between two, and
/// no line break after the last.
pub fn stmt_list(p: &mut Printer<'_>, list: &[StmtId], body: Body, next_is_rbrace: bool) {
    let tree = p.source.tree;
    if body == Body::Indented {
        space(p, Space::Indent);
    }
    let mut mark = LineMark::default();
    // How many statements are printed. Empty ones are left out.
    let mut printed = 0;
    for &s in list {
        if matches!(s.kind(), Stmt::Empty(_)) {
            continue;
        }
        // No line break starts the output of a part of a program.
        if !p.output.is_empty() {
            let line = p.line_for(tree.pos(s));
            let new_section = printed == 0 || body == Body::Clauses || p.lines_from(&mut mark) > 0;
            linebreak(p, line, 1, Space::Ignore, new_section);
        }
        p.record_line(&mut mark);
        stmt(p, s, next_is_rbrace && printed + 1 == list.len());
        // A label is on a line of its own, and the lines are counted
        // from the statement behind the labels.
        let mut inner = s;
        while let Stmt::Labeled(labeled) = inner.kind() {
            p.skip_line(&mut mark);
            inner = tree.get(labeled).stmt;
        }
        printed += 1;
    }
    if body == Body::Indented {
        space(p, Space::Unindent);
    }
}

/// Go's `block`: a block of two lines at least.
pub fn block(p: &mut Printer<'_>, b: BlockStmt, body: Body) {
    set_pos(p, b.lbrace);
    token(p, Token::Lbrace);
    stmt_list(p, p.source.tree.list(b.list), body, true);
    let line = p.line_for(b.rbrace);
    linebreak(p, line, 1, Space::Ignore, true);
    set_pos(p, b.rbrace);
    token(p, Token::Rbrace);
}

/// Go's `stmt`. `next_is_rbrace` says that the closing brace of the
/// block follows the statement.
pub fn stmt(p: &mut Printer<'_>, s: StmtId, next_is_rbrace: bool) {
    if p.stack.is_spent() {
        return;
    }
    let tree = p.source.tree;
    set_pos(p, tree.pos(s));
    match s.kind() {
        Stmt::Bad(_) => text(p, "BadStmt"),
        Stmt::Decl(id) => decl(p, tree.get(id).decl),
        Stmt::Empty(_) => {}
        Stmt::Labeled(id) => labeled(p, tree.get(id), next_is_rbrace),
        Stmt::Expr(id) => expr0(p, tree.get(id).x, 1),
        Stmt::Send(id) => send(p, tree.get(id)),
        Stmt::IncDec(id) => inc_dec(p, tree.get(id)),
        Stmt::Assign(id) => assign(p, tree.get(id)),
        Stmt::Go(id) => keyword_call(p, Token::Go, tree.get(id).call.into()),
        Stmt::Defer(id) => keyword_call(p, Token::Defer, tree.get(id).call.into()),
        Stmt::Return(id) => return_stmt(p, tree.get(id)),
        Stmt::Branch(id) => branch(p, tree.get(id)),
        Stmt::Block(id) => block(p, tree.get(id), Body::Indented),
        Stmt::If(id) => if_stmt(p, tree.get(id), next_is_rbrace),
        Stmt::Case(id) => case_clause(p, tree.get(id), next_is_rbrace),
        Stmt::Switch(id) => switch_stmt(p, tree.get(id)),
        Stmt::TypeSwitch(id) => type_switch_stmt(p, tree.get(id)),
        Stmt::Comm(id) => comm_clause(p, tree.get(id), next_is_rbrace),
        Stmt::Select(id) => select_stmt(p, tree.get(id)),
        Stmt::For(id) => for_stmt(p, tree.get(id)),
        Stmt::Range(id) => range_stmt(p, tree.get(id)),
    }
}

fn labeled(p: &mut Printer<'_>, s: LabeledStmt, next_is_rbrace: bool) {
    let tree = p.source.tree;
    // An unindent directly after a line break is applied before it when
    // no comment is between them: see `write_whitespace`.
    space(p, Space::Unindent);
    expr(p, s.label.into());
    set_pos(p, s.colon);
    token(p, Token::Colon);
    space(p, Space::Indent);
    if !matches!(s.stmt.kind(), Stmt::Empty(_)) {
        let line = p.line_for(tree.pos(s.stmt));
        linebreak(p, line, 1, Space::Ignore, true);
    } else if !next_is_rbrace {
        // A label needs a statement unless the block ends after it.
        space(p, Space::Newline);
        set_pos(p, tree.pos(s.stmt));
        token(p, Token::Semicolon);
        return;
    }
    stmt(p, s.stmt, next_is_rbrace);
}

fn send(p: &mut Printer<'_>, s: SendStmt) {
    expr0(p, s.chan, 1);
    space(p, Space::Blank);
    set_pos(p, s.arrow);
    token(p, Token::Arrow);
    space(p, Space::Blank);
    expr0(p, s.value, 1);
}

fn inc_dec(p: &mut Printer<'_>, s: IncDecStmt) {
    expr0(p, s.x, 2);
    set_pos(p, s.tok_pos);
    token(p, s.tok);
}

fn assign(p: &mut Printer<'_>, s: AssignStmt) {
    let tree = p.source.tree;
    let (lhs, rhs) = (tree.list(s.lhs), tree.list(s.rhs));
    let depth = if lhs.len() > 1 && rhs.len() > 1 { 2 } else { 1 };
    let mut around = Around {
        prev: lhs.first().map_or(s.tok_pos, |&first| tree.pos(first)),
        next: s.tok_pos,
    };
    expr_list(p, lhs, depth, ListMode::default(), around);
    space(p, Space::Blank);
    set_pos(p, s.tok_pos);
    token(p, s.tok);
    space(p, Space::Blank);
    around = Around {
        prev: s.tok_pos,
        ..Around::NOTHING
    };
    expr_list(p, rhs, depth, ListMode::default(), around);
}

/// A `go` or a `defer` statement.
fn keyword_call(p: &mut Printer<'_>, keyword: Token, call: ExprId) {
    token(p, keyword);
    space(p, Space::Blank);
    expr(p, call);
}

fn return_stmt(p: &mut Printer<'_>, s: ReturnStmt) {
    let results = p.source.tree.list(s.results);
    token(p, Token::Return);
    if results.is_empty() {
        return;
    }
    space(p, Space::Blank);
    // Without the tokens around the list, no line break goes before the
    // first result.
    if indent_list(p, results) {
        // Indented as a whole, where that looks better.
        let mode = ListMode {
            comma_term: false,
            no_indent: true,
        };
        space(p, Space::Indent);
        expr_list(p, results, 1, mode, Around::NOTHING);
        space(p, Space::Unindent);
    } else {
        expr_list(p, results, 1, ListMode::default(), Around::NOTHING);
    }
}

fn branch(p: &mut Printer<'_>, s: BranchStmt) {
    token(p, s.tok);
    if let Some(label) = s.label {
        space(p, Space::Blank);
        expr(p, label.into());
    }
}
