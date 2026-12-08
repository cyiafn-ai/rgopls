//! Expressions.

use super::sets::stmt_start;
use super::state::{Parser, commit};
use super::stmts::parse_body;
use super::types::{pack_index_expr, parse_func_type, parse_ident, parse_type, try_ident_or_type};
use crate::ast::{
    BadExpr, BasicLit, BinaryExpr, CallExpr, ChanDir, CompositeLit, Expr, ExprId, FuncLit, Ident,
    IndexExpr, KeyValueExpr, ParenExpr, Pos, SelectorExpr, SliceExpr, StarExpr, TypeAssertExpr,
    UnaryExpr, unparen,
};
use crate::token::{LOWEST_PRECEDENCE, Token};

/// Reads expressions separated by commas onto the list under
/// construction, and returns where the first one is there.
pub fn parse_expr_list(p: &mut Parser<'_>) -> usize {
    let mark = p.exprs.len();
    let first = parse_expr(p);
    p.exprs.push(first);
    while p.tok == Token::Comma {
        p.next();
        let x = parse_expr(p);
        p.exprs.push(x);
    }
    mark
}

/// As [`parse_expr_list`], reading `=` as a mistyped `==` if `in_rhs`.
pub fn parse_list(p: &mut Parser<'_>, in_rhs: bool) -> usize {
    let old = p.in_rhs;
    p.in_rhs = in_rhs;
    let mark = parse_expr_list(p);
    p.in_rhs = old;
    mark
}

/// Reads a function type, and the body after it if there is one.
fn parse_func_type_or_lit(p: &mut Parser<'_>) -> ExprId {
    let ty = parse_func_type(p);
    if p.tok != Token::Lbrace {
        return ty.into();
    }
    p.expr_lev += 1;
    let body = parse_body(p);
    p.expr_lev -= 1;
    p.expr(FuncLit { ty, body })
}

/// Reads an operand: a name, a literal, an expression in parentheses, a
/// function literal or a type.
fn parse_operand(p: &mut Parser<'_>) -> ExprId {
    if p.tok == Token::Ident {
        parse_ident(p).into()
    } else if p.tok.is_literal() {
        let lit = BasicLit {
            pos: p.pos,
            end: p.end(),
            kind: p.tok,
        };
        p.next();
        p.expr(lit)
    } else if p.tok == Token::Lparen {
        let lparen = p.pos;
        p.next();
        p.expr_lev += 1;
        // A type may be in parentheses too.
        let x = parse_rhs(p);
        p.expr_lev -= 1;
        let rparen = p.expect(Token::Rparen);
        p.expr(ParenExpr { lparen, x, rparen })
    } else if p.tok == Token::Func {
        parse_func_type_or_lit(p)
    } else {
        try_ident_or_type(p).unwrap_or_else(|| {
            let pos = p.pos;
            p.error_expected(pos, "operand");
            p.advance(stmt_start);
            p.bad_expr(pos)
        })
    }
}

/// Reads the `(T)` or `(type)` of a type assertion on `x`.
fn parse_type_assertion(p: &mut Parser<'_>, x: ExprId) -> ExprId {
    let lparen = p.expect(Token::Lparen);
    let ty = if p.tok == Token::Type {
        // The guard of a type switch.
        p.next();
        None
    } else {
        Some(parse_type(p))
    };
    let rparen = p.expect(Token::Rparen);
    p.expr(TypeAssertExpr {
        x,
        lparen,
        ty,
        rparen,
    })
}

/// The indices of a slice expression as they are read.
struct Slice {
    index: [Option<ExprId>; 3],
    colons: [Pos; 2],
    ncolons: usize,
}

/// Reads the indices of a slice expression from its first colon.
fn parse_slice_indices(p: &mut Parser<'_>, slice: &mut Slice) {
    while p.tok == Token::Colon && slice.ncolons < slice.colons.len() {
        if let Some(colon) = slice.colons.get_mut(slice.ncolons) {
            *colon = p.pos;
        }
        slice.ncolons += 1;
        p.next();
        if !matches!(p.tok, Token::Colon | Token::Rbrack | Token::Eof) {
            let x = parse_rhs(p);
            if let Some(index) = slice.index.get_mut(slice.ncolons) {
                *index = Some(x);
            }
        }
    }
}

/// Makes the slice expression of `x` from its indices. A slice with two
/// colons needs the indices after each of them.
fn slice_expr(p: &mut Parser<'_>, x: ExprId, lbrack: Pos, slice: &Slice, rbrack: Pos) -> ExprId {
    let [low, mut high, mut max] = slice.index;
    let [first, second] = slice.colons;
    let slice3 = slice.ncolons == 2;
    if slice3 && high.is_none() {
        p.error(first, "middle index required in 3-index slice");
        high = Some(p.expr(BadExpr {
            from: first.plus(1),
            to: second,
        }));
    }
    if slice3 && max.is_none() {
        p.error(second, "final index required in 3-index slice");
        max = Some(p.expr(BadExpr {
            from: second.plus(1),
            to: rbrack,
        }));
    }
    p.expr(SliceExpr {
        x,
        lbrack,
        low,
        high,
        max,
        slice3,
        rbrack,
    })
}

/// Reads what follows `x` at a `[`: an index, slice indices or type
/// arguments.
fn parse_index_or_slice_or_instance(p: &mut Parser<'_>, x: ExprId) -> ExprId {
    let lbrack = p.expect(Token::Lbrack);
    if p.tok == Token::Rbrack {
        // An empty index is an error, and the parser goes on.
        p.error_expected(p.pos, "operand");
        let rbrack = p.pos;
        p.next();
        let index = p.expr(BadExpr {
            from: rbrack,
            to: rbrack,
        });
        return p.expr(IndexExpr {
            x,
            lbrack,
            index,
            rbrack,
        });
    }
    p.expr_lev += 1;
    let mut slice = Slice {
        index: [None; 3],
        colons: [Pos::NONE; 2],
        ncolons: 0,
    };
    let mark = p.exprs.len();
    let first = (p.tok != Token::Colon).then(|| parse_rhs(p));
    slice.index = [first, None, None];
    if p.tok == Token::Colon {
        parse_slice_indices(p, &mut slice);
    } else if p.tok == Token::Comma {
        // Type arguments.
        p.exprs.extend(first);
        while p.tok == Token::Comma {
            p.next();
            if !matches!(p.tok, Token::Rbrack | Token::Eof) {
                let ty = parse_type(p);
                p.exprs.push(ty);
            }
        }
    }
    p.expr_lev -= 1;
    let rbrack = p.expect(Token::Rbrack);
    if slice.ncolons > 0 {
        return slice_expr(p, x, lbrack, &slice, rbrack);
    }
    if p.exprs.len() > mark {
        return pack_index_expr(p, x, lbrack, mark, rbrack);
    }
    let index = first.unwrap_or_else(|| p.bad_expr(rbrack));
    p.expr(IndexExpr {
        x,
        lbrack,
        index,
        rbrack,
    })
}

/// Reads the arguments of a call of `fun`.
fn parse_call_or_conversion(p: &mut Parser<'_>, fun: ExprId) -> ExprId {
    let lparen = p.expect(Token::Lparen);
    p.expr_lev += 1;
    let mark = p.exprs.len();
    let mut ellipsis = Pos::NONE;
    while p.tok != Token::Rparen && p.tok != Token::Eof && !ellipsis.is_valid() {
        // The argument of a builtin may be a type.
        let arg = parse_rhs(p);
        p.exprs.push(arg);
        if p.tok == Token::Ellipsis {
            ellipsis = p.pos;
            p.next();
        }
        if !p.at_comma("argument list", Token::Rparen) {
            break;
        }
        p.next();
    }
    p.expr_lev -= 1;
    let rparen = p.expect_closing(Token::Rparen, "argument list");
    let args = commit(&mut p.tree, &mut p.exprs, mark);
    p.expr(CallExpr {
        fun,
        lparen,
        args,
        ellipsis,
        rparen,
    })
}

/// Reads the key or the value of an element of a composite literal.
fn parse_value(p: &mut Parser<'_>) -> ExprId {
    if p.tok == Token::Lbrace {
        parse_literal_value(p, None)
    } else {
        parse_expr(p)
    }
}

/// Reads one element of a composite literal.
fn parse_element(p: &mut Parser<'_>) -> ExprId {
    let key = parse_value(p);
    if p.tok != Token::Colon {
        return key;
    }
    let colon = p.pos;
    p.next();
    let value = parse_value(p);
    p.expr(KeyValueExpr { key, colon, value })
}

/// Reads the braces of a composite literal of type `ty`. An element of an
/// outer literal has no type of its own.
fn parse_literal_value(p: &mut Parser<'_>, ty: Option<ExprId>) -> ExprId {
    p.enter();
    let lbrace = p.expect(Token::Lbrace);
    let mark = p.exprs.len();
    p.expr_lev += 1;
    while p.tok != Token::Rbrace && p.tok != Token::Eof {
        let element = parse_element(p);
        p.exprs.push(element);
        if !p.at_comma("composite literal", Token::Rbrace) {
            break;
        }
        p.next();
    }
    p.expr_lev -= 1;
    let rbrace = p.expect(Token::Rbrace);
    let elts = commit(&mut p.tree, &mut p.exprs, mark);
    p.leave();
    p.expr(CompositeLit {
        ty,
        lbrace,
        elts,
        rbrace,
    })
}

/// Reads what follows `x` at a `.`: a selector or a type assertion.
fn parse_selector_or_assertion(p: &mut Parser<'_>, x: ExprId) -> ExprId {
    p.next();
    if p.tok == Token::Lparen {
        return parse_type_assertion(p, x);
    }
    let sel = if p.tok == Token::Ident {
        parse_ident(p)
    } else {
        let pos = p.pos;
        p.error_expected(pos, "selector or type assertion");
        // A `}` is left for the block it closes: the statement after an
        // unfinished `x.` then still parses.
        if p.tok != Token::Rbrace {
            p.next();
        }
        p.tree.push(Ident { pos, len: 0 })
    };
    p.expr(SelectorExpr { x, sel })
}

/// Whether a `{` after `x` starts a composite literal of type `x`.
fn takes_literal_value(p: &mut Parser<'_>, x: ExprId) -> bool {
    let ty = unparen(&p.tree, x);
    // A name may also be the last word of a control clause's header,
    // before its block.
    let name = matches!(
        ty.kind(),
        Expr::Bad(_) | Expr::Ident(_) | Expr::Selector(_) | Expr::Index(_) | Expr::IndexList(_)
    );
    let composite = matches!(
        ty.kind(),
        Expr::ArrayType(_) | Expr::StructType(_) | Expr::MapType(_)
    );
    let literal_type = composite || (name && p.expr_lev >= 0);
    if literal_type && ty != x {
        let pos = p.tree.pos(ty);
        p.error(pos, "cannot parenthesize type in composite literal");
    }
    literal_type
}

/// Reads a primary expression: an operand and the selectors, indices,
/// calls and literal values after it. `x` is the operand if the caller
/// has read it.
pub fn parse_primary_expr(p: &mut Parser<'_>, x: Option<ExprId>) -> ExprId {
    let mut x = x.unwrap_or_else(|| parse_operand(p));
    let base = p.nest_lev;
    loop {
        p.enter_loop();
        x = if p.tok == Token::Period {
            parse_selector_or_assertion(p, x)
        } else if p.tok == Token::Lbrack {
            parse_index_or_slice_or_instance(p, x)
        } else if p.tok == Token::Lparen {
            parse_call_or_conversion(p, x)
        } else if p.tok == Token::Lbrace && takes_literal_value(p, x) {
            parse_literal_value(p, Some(x))
        } else {
            break;
        };
    }
    p.nest_lev = base;
    x
}

/// Makes the channel type `chan_type`, which follows a `<-` at `arrow`,
/// a receive-only one. `<-chan T` is read as `<-` and `chan T`, and so
/// on down a `<-chan <-chan T`.
fn receive_only(p: &mut Parser<'_>, chan_type: ExprId, mut arrow: Pos) {
    let mut next = Some(chan_type);
    let mut dir = ChanDir::Send;
    while dir == ChanDir::Send
        && let Some(Expr::ChanType(id)) = next.map(ExprId::kind)
    {
        let mut ty = p.tree.get(id);
        if ty.dir == ChanDir::Recv {
            p.error_expected(ty.arrow, "'chan'");
        }
        (arrow, ty.begin, ty.arrow) = (ty.arrow, arrow, arrow);
        (dir, ty.dir) = (ty.dir, ChanDir::Recv);
        p.tree.set(id, ty);
        next = Some(ty.value);
    }
    if dir == ChanDir::Send {
        p.error_expected(arrow, "channel type");
    }
}

/// Whether `tok` is a unary operator that needs no special reading.
const fn is_unary_operator(tok: Token) -> bool {
    use Token as T;
    matches!(tok, T::Add | T::Sub | T::Not | T::Xor | T::And | T::Tilde)
}

/// Reads a unary expression.
pub fn parse_unary_expr(p: &mut Parser<'_>) -> ExprId {
    p.enter();
    let (pos, op) = (p.pos, p.tok);
    let x = if op == Token::Arrow || op == Token::Mul || is_unary_operator(op) {
        p.next();
        let x = parse_unary_expr(p);
        if op == Token::Mul {
            p.expr(StarExpr { star: pos, x })
        } else if op == Token::Arrow && matches!(x.kind(), Expr::ChanType(_)) {
            receive_only(p, x, pos);
            x
        } else {
            p.expr(UnaryExpr { op_pos: pos, op, x })
        }
    } else {
        parse_primary_expr(p, None)
    };
    p.leave();
    x
}

/// Reads a binary expression whose operators have at least the
/// precedence `prec1`. `x` is the left operand if the caller has read it.
pub fn parse_binary_expr(p: &mut Parser<'_>, x: Option<ExprId>, prec1: u8) -> ExprId {
    let mut x = x.unwrap_or_else(|| parse_unary_expr(p));
    let base = p.nest_lev;
    loop {
        p.enter_loop();
        // On the right of an assignment a `=` is a mistyped `==`.
        let op = if p.in_rhs && p.tok == Token::Assign {
            Token::Eql
        } else {
            p.tok
        };
        let prec = op.precedence();
        if prec < prec1 {
            break;
        }
        let op_pos = p.expect(op);
        let y = parse_binary_expr(p, None, prec + 1);
        x = p.expr(BinaryExpr { x, op_pos, op, y });
    }
    p.nest_lev = base;
    x
}

/// Reads an expression, which may be a type.
pub fn parse_expr(p: &mut Parser<'_>) -> ExprId {
    parse_binary_expr(p, None, LOWEST_PRECEDENCE + 1)
}

/// Reads an expression in which `=` is a mistyped `==`.
pub fn parse_rhs(p: &mut Parser<'_>) -> ExprId {
    let old = p.in_rhs;
    p.in_rhs = true;
    let x = parse_expr(p);
    p.in_rhs = old;
    x
}
