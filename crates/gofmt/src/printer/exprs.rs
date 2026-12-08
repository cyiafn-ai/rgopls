//! Expressions and types: Go's `expr1`.

use gosyntax::ast::{
    ArrayType, BasicLit, ChanDir, ChanType, Ellipsis, Expr, ExprId, FuncLit, KeyValueExpr, MapType,
    ParenExpr,
};
use gosyntax::token::Token;

use super::Printer;
use super::binary::{binary_expr, reduce_depth};
use super::calls::{call, composite_lit, index, index_list, selector_expr, slice, type_assert};
use super::fields::field_list;
use super::items::{ident, literal, set_pos, space, text, token};
use super::numbers::normalized_number;
use super::params::signature;
use super::size::{distance_from, func_body};
use super::space::Space;
use crate::Mode;

/// Go's `expr`.
pub fn expr(p: &mut Printer<'_>, x: ExprId) {
    expr0(p, x, 1);
}

/// Go's `expr0` and `expr1`: prints `x`. `depth` is 1 for an expression
/// of its own and grows inside binary expressions, calls and indexes,
/// where operators lose their blanks.
///
/// Go's `expr1` also takes a precedence, and puts a unary or a pointer
/// expression in parentheses when it is the operand of something that
/// binds tighter. The parser makes a parenthesized expression there, so
/// that never happens for a tree of the parser.
pub fn expr0(p: &mut Printer<'_>, x: ExprId, depth: usize) {
    if p.stack.is_spent() {
        return;
    }
    let tree = p.source.tree;
    set_pos(p, tree.pos(x));
    match x.kind() {
        Expr::Bad(_) => text(p, "BadExpr"),
        Expr::Ident(id) => ident(p, id),
        Expr::Binary(id) => binary_expr(p, tree.get(id), depth),
        Expr::KeyValue(id) => key_value(p, tree.get(id)),
        Expr::Star(id) => {
            token(p, Token::Mul);
            expr(p, tree.get(id).x);
        }
        Expr::Unary(id) => {
            let unary = tree.get(id);
            token(p, unary.op);
            expr0(p, unary.x, depth);
        }
        Expr::BasicLit(id) => basic_lit(p, tree.get(id)),
        Expr::FuncLit(id) => func_lit(p, tree.get(id)),
        Expr::Paren(id) => paren(p, tree.get(id), depth),
        Expr::Selector(id) => drop(selector_expr(p, tree.get(id), depth, false)),
        Expr::TypeAssert(id) => type_assert(p, tree.get(id), depth),
        Expr::Index(id) => index(p, tree.get(id), depth),
        Expr::IndexList(id) => index_list(p, tree.get(id), depth),
        Expr::Slice(id) => slice(p, tree.get(id), depth),
        Expr::Call(id) => call(p, tree.get(id), depth),
        Expr::CompositeLit(id) => composite_lit(p, tree.get(id), depth),
        Expr::Ellipsis(id) => ellipsis(p, tree.get(id)),
        Expr::ArrayType(id) => array_type(p, tree.get(id)),
        Expr::StructType(id) => {
            token(p, Token::Struct);
            field_list(p, tree.get(tree.get(id).fields), true);
        }
        Expr::FuncType(id) => {
            token(p, Token::Func);
            signature(p, tree.get(id));
        }
        Expr::InterfaceType(id) => {
            token(p, Token::Interface);
            field_list(p, tree.get(tree.get(id).methods), false);
        }
        Expr::MapType(id) => map_type(p, tree.get(id)),
        Expr::ChanType(id) => chan_type(p, tree.get(id)),
    }
}

fn key_value(p: &mut Printer<'_>, x: KeyValueExpr) {
    expr(p, x.key);
    set_pos(p, x.colon);
    token(p, Token::Colon);
    space(p, Space::Blank);
    expr(p, x.value);
}

fn basic_lit(p: &mut Printer<'_>, x: BasicLit) {
    let value = x.value(p.source.src);
    if p.config.mode.has(Mode::NORMALIZE_NUMBERS) {
        literal(p, x, &normalized_number(x.kind, &value));
    } else {
        literal(p, x, &value);
    }
}

fn func_lit(p: &mut Printer<'_>, x: FuncLit) {
    let tree = p.source.tree;
    // The position is set already: the literal starts with its type.
    let pos = tree.pos(ExprId::from(x.ty));
    token(p, Token::Func);
    // How the size of the header is taken is told at `func_decl`.
    let start = p.out.column - 4;
    signature(p, tree.get(x.ty));
    let header = distance_from(p, pos, start);
    func_body(p, header, Space::Blank, Some(tree.get(x.body)));
}

fn paren(p: &mut Printer<'_>, x: ParenExpr, depth: usize) {
    if matches!(x.x.kind(), Expr::Paren(_)) {
        // One pair of parentheses is enough.
        expr0(p, x.x, depth);
        return;
    }
    token(p, Token::Lparen);
    expr0(p, x.x, reduce_depth(depth));
    set_pos(p, x.rparen);
    token(p, Token::Rparen);
}

fn ellipsis(p: &mut Printer<'_>, x: Ellipsis) {
    token(p, Token::Ellipsis);
    if let Some(elt) = x.elt {
        expr(p, elt);
    }
}

fn array_type(p: &mut Printer<'_>, x: ArrayType) {
    token(p, Token::Lbrack);
    if let Some(len) = x.len {
        expr(p, len);
    }
    token(p, Token::Rbrack);
    expr(p, x.elt);
}

fn map_type(p: &mut Printer<'_>, x: MapType) {
    token(p, Token::Map);
    token(p, Token::Lbrack);
    expr(p, x.key);
    token(p, Token::Rbrack);
    expr(p, x.value);
}

fn chan_type(p: &mut Printer<'_>, x: ChanType) {
    match x.dir {
        ChanDir::Both => token(p, Token::Chan),
        ChanDir::Recv => {
            token(p, Token::Arrow);
            token(p, Token::Chan);
        }
        ChanDir::Send => {
            token(p, Token::Chan);
            set_pos(p, x.arrow);
            token(p, Token::Arrow);
        }
    }
    space(p, Space::Blank);
    expr(p, x.value);
}
