//! Selectors, calls, indexes and composite literals.

use gosyntax::ast::{
    CallExpr, ChanDir, CompositeLit, Expr, ExprId, IndexExpr, IndexListExpr, SelectorExpr,
    SliceExpr, TypeAssertExpr,
};
use gosyntax::token::{HIGHEST_PRECEDENCE, Token};

use super::exprs::{expr, expr0, expr1};
use super::items::{ident, set_pos, space, toggle, token};
use super::lists::{Around, ListMode, expr_list};
use super::space::Space;
use super::{NO_EXTRA_BLANK, NO_EXTRA_LINEBREAK, Printer};

/// A list that a comma ends when the closing token is on another line.
const COMMA_TERM: ListMode = ListMode {
    comma_term: true,
    no_indent: false,
};

/// Go's `selectorExpr`. Returns whether the selector is on another line
/// than the expression before it. For the function of a call
/// (`is_method`) the indentation of that line stays for the arguments,
/// and the caller takes it back.
pub fn selector_expr(p: &mut Printer<'_>, x: SelectorExpr, depth: usize, is_method: bool) -> bool {
    let tree = p.source.tree;
    expr1(p, x.x, HIGHEST_PRECEDENCE, depth);
    token(p, Token::Period);
    let sel = tree.get(x.sel).pos;
    let broken = p.pos.line < p.line_for(sel);
    if broken {
        space(p, Space::Indent);
        space(p, Space::Newline);
    }
    set_pos(p, sel);
    ident(p, x.sel);
    if broken && !is_method {
        space(p, Space::Unindent);
    }
    broken
}

pub fn type_assert(p: &mut Printer<'_>, x: TypeAssertExpr, depth: usize) {
    expr1(p, x.x, HIGHEST_PRECEDENCE, depth);
    token(p, Token::Period);
    set_pos(p, x.lparen);
    token(p, Token::Lparen);
    match x.ty {
        Some(ty) => expr(p, ty),
        None => token(p, Token::Type),
    }
    set_pos(p, x.rparen);
    token(p, Token::Rparen);
}

pub fn index(p: &mut Printer<'_>, x: IndexExpr, depth: usize) {
    expr1(p, x.x, HIGHEST_PRECEDENCE, 1);
    set_pos(p, x.lbrack);
    token(p, Token::Lbrack);
    expr0(p, x.index, depth + 1);
    set_pos(p, x.rbrack);
    token(p, Token::Rbrack);
}

pub fn index_list(p: &mut Printer<'_>, x: IndexListExpr, depth: usize) {
    expr1(p, x.x, HIGHEST_PRECEDENCE, 1);
    set_pos(p, x.lbrack);
    token(p, Token::Lbrack);
    let around = Around {
        prev: x.lbrack,
        next: x.rbrack,
    };
    expr_list(
        p,
        p.source.tree.list(x.indices),
        depth + 1,
        COMMA_TERM,
        around,
    );
    set_pos(p, x.rbrack);
    token(p, Token::Rbrack);
}

pub fn slice(p: &mut Printer<'_>, x: SliceExpr, depth: usize) {
    expr1(p, x.x, HIGHEST_PRECEDENCE, 1);
    set_pos(p, x.lbrack);
    token(p, Token::Lbrack);
    let all = [x.low, x.high, x.max];
    let indices = all
        .get(..if x.max.is_some() { 3 } else { 2 })
        .unwrap_or_default();
    // Blanks go around the colons of an expression of its own that has
    // two indices or more, one of them a binary expression.
    let binary = |index: &ExprId| matches!(index.kind(), Expr::Binary(_));
    let blanks =
        depth <= 1 && indices.iter().flatten().count() > 1 && indices.iter().flatten().any(binary);
    let mut before = None;
    for (at, &index) in indices.iter().enumerate() {
        if at > 0 {
            if before.is_some() && blanks {
                space(p, Space::Blank);
            }
            token(p, Token::Colon);
            if index.is_some() && blanks {
                space(p, Space::Blank);
            }
        }
        if let Some(index) = index {
            expr0(p, index, depth + 1);
        }
        before = index;
    }
    set_pos(p, x.rbrack);
    token(p, Token::Rbrack);
}

pub fn call(p: &mut Printer<'_>, x: CallExpr, depth: usize) {
    let tree = p.source.tree;
    let args = tree.list(x.args);
    let depth = depth + usize::from(args.len() > 1);
    // A conversion to a function type or to a receive-only channel type
    // needs parentheses around the type.
    let fun = x.fun.kind();
    let paren = matches!(fun, Expr::FuncType(_))
        || matches!(fun, Expr::ChanType(chan) if tree.get(chan).dir == ChanDir::Recv);
    if paren {
        token(p, Token::Lparen);
    }
    let was_indented = if let Expr::Selector(selector) = x.fun.kind() {
        selector_expr(p, tree.get(selector), depth, true)
    } else {
        expr1(p, x.fun, HIGHEST_PRECEDENCE, depth);
        false
    };
    if paren {
        token(p, Token::Rparen);
    }
    set_pos(p, x.lparen);
    token(p, Token::Lparen);
    let mut around = Around {
        prev: x.lparen,
        next: x.rparen,
    };
    if x.ellipsis.is_valid() {
        around.next = x.ellipsis;
        expr_list(p, args, depth, ListMode::default(), around);
        set_pos(p, x.ellipsis);
        token(p, Token::Ellipsis);
        if x.rparen.is_valid() && p.line_for(x.ellipsis) < p.line_for(x.rparen) {
            token(p, Token::Comma);
            space(p, Space::Formfeed);
        }
    } else {
        expr_list(p, args, depth, COMMA_TERM, around);
    }
    set_pos(p, x.rparen);
    token(p, Token::Rparen);
    if was_indented {
        space(p, Space::Unindent);
    }
}

pub fn composite_lit(p: &mut Printer<'_>, x: CompositeLit, depth: usize) {
    // An element that is a composite literal itself may have no type.
    if let Some(ty) = x.ty {
        expr1(p, ty, HIGHEST_PRECEDENCE, depth);
    }
    p.level += 1;
    set_pos(p, x.lbrace);
    token(p, Token::Lbrace);
    let elts = p.source.tree.list(x.elts);
    let around = Around {
        prev: x.lbrace,
        next: x.rbrace,
    };
    expr_list(p, elts, 1, COMMA_TERM, around);
    // No line break after a `/* */` comment before the closing brace: it
    // would break the code where no comma ends the list. No blank either
    // unless the literal is empty.
    let mode = NO_EXTRA_LINEBREAK | if elts.is_empty() { 0 } else { NO_EXTRA_BLANK };
    // The indentation is for a comment alone before the closing brace.
    space(p, Space::Indent);
    space(p, Space::Unindent);
    toggle(p, mode);
    set_pos(p, x.rbrace);
    token(p, Token::Rbrace);
    toggle(p, mode);
    p.level -= 1;
}
