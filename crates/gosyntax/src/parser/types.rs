//! Identifiers and types.

use super::exprs::parse_rhs;
use super::params::{parse_params, parse_results, parse_type_parameters};
use super::sets::expr_end;
use super::state::{Param, Parser, commit};
use super::structs::{parse_interface_type, parse_struct_type};
use crate::ast::{
    ArrayType, BadExpr, ChanDir, ChanType, Ellipsis, ExprId, FuncType, Id, Ident, IndexExpr,
    IndexListExpr, List, MapType, ParenExpr, Pos, SelectorExpr, StarExpr,
};
use crate::token::Token;

/// Reads an identifier. Where the source has none, the name is `_` at
/// the current token, and that is an error.
pub fn parse_ident(p: &mut Parser<'_>) -> Id<Ident> {
    let pos = p.pos;
    let len = if p.tok == Token::Ident {
        let len = p.lexeme.end - p.lexeme.pos;
        p.next();
        len
    } else {
        p.expect(Token::Ident);
        0
    };
    p.tree.push(Ident { pos, len })
}

/// Reads identifiers separated by commas.
pub fn parse_ident_list(p: &mut Parser<'_>) -> List<Id<Ident>> {
    let mark = p.idents.len();
    let first = parse_ident(p);
    p.idents.push(first);
    while p.tok == Token::Comma {
        p.next();
        let ident = parse_ident(p);
        p.idents.push(ident);
    }
    commit(&mut p.tree, &mut p.idents, mark)
}

/// Reads a type. Where the source has none, the type is a bad expression
/// up to the next token that can follow an expression.
pub fn parse_type(p: &mut Parser<'_>) -> ExprId {
    try_ident_or_type(p).unwrap_or_else(|| {
        let pos = p.pos;
        p.error_expected(pos, "type");
        p.advance(expr_end);
        p.bad_expr(pos)
    })
}

/// Reads a type name, which starts with `ident` if that is given, and the
/// type arguments after it.
pub fn parse_qualified_ident(p: &mut Parser<'_>, ident: Option<Id<Ident>>) -> ExprId {
    let name = parse_type_name(p, ident);
    if p.tok == Token::Lbrack {
        parse_type_instance(p, name)
    } else {
        name
    }
}

/// Reads `name` or `package.name`, where the first identifier is `ident`
/// if that is given.
pub fn parse_type_name(p: &mut Parser<'_>, ident: Option<Id<Ident>>) -> ExprId {
    let ident = ident.unwrap_or_else(|| parse_ident(p));
    if p.tok == Token::Period {
        p.next();
        let sel = parse_ident(p);
        let x = ident.into();
        p.expr(SelectorExpr { x, sel })
    } else {
        ident.into()
    }
}

/// Reads an array or slice type after its `[` at `lbrack`. `len` is the
/// length if the caller has read it.
pub fn parse_array_type(p: &mut Parser<'_>, lbrack: Pos, len: Option<ExprId>) -> ExprId {
    let len = len.or_else(|| array_length(p));
    if p.tok == Token::Comma {
        // A trailing comma is accepted after a type parameter and nowhere
        // else.
        p.error(p.pos, "unexpected comma; expecting ]");
        p.next();
    }
    p.expect(Token::Rbrack);
    let elt = parse_type(p);
    p.expr(ArrayType { lbrack, len, elt })
}

/// Reads the length of an array type: `...`, an expression, or nothing
/// for a slice type.
fn array_length(p: &mut Parser<'_>) -> Option<ExprId> {
    p.expr_lev += 1;
    let len = if p.tok == Token::Ellipsis {
        let ellipsis = p.pos;
        p.next();
        Some(p.expr(Ellipsis {
            ellipsis,
            elt: None,
        }))
    } else if p.tok == Token::Rbrack {
        None
    } else {
        Some(parse_rhs(p))
    };
    p.expr_lev -= 1;
    len
}

/// Reads what follows the identifier `x` at a `[`: the array type of a
/// field or parameter named `x`, or the type arguments of a type `x`,
/// which then has no name.
pub fn parse_array_field_or_type_instance(p: &mut Parser<'_>, x: Id<Ident>) -> Param {
    let lbrack = p.expect(Token::Lbrack);
    let mark = p.exprs.len();
    // Where the comma before the `]` is, if there is one.
    let mut trailing_comma = Pos::NONE;
    if p.tok != Token::Rbrack {
        p.expr_lev += 1;
        let first = parse_rhs(p);
        p.exprs.push(first);
        while p.tok == Token::Comma {
            let comma = p.pos;
            p.next();
            if p.tok == Token::Rbrack {
                trailing_comma = comma;
            } else {
                let arg = parse_rhs(p);
                p.exprs.push(arg);
            }
        }
        p.expr_lev -= 1;
    }
    let rbrack = p.expect(Token::Rbrack);
    let name = Some(x);
    let elt = match p.exprs.len() - mark {
        0 => Some(parse_type(p)),
        1 => try_ident_or_type(p),
        _ => None,
    };
    let Some(elt) = elt else {
        let ty = Some(pack_index_expr(p, x.into(), lbrack, mark, rbrack));
        return Param { name: None, ty };
    };
    let len = p.exprs.get(mark).copied();
    p.exprs.truncate(mark);
    if len.is_some() && trailing_comma.is_valid() {
        // A trailing comma is an error in an array length.
        p.error(trailing_comma, "unexpected comma; expecting ]");
    }
    let ty = Some(p.expr(ArrayType { lbrack, len, elt }));
    Param { name, ty }
}

/// Makes `x[index]` or `x[a, b]` of the expressions from `mark` on of the
/// list under construction.
pub fn pack_index_expr(
    p: &mut Parser<'_>,
    x: ExprId,
    lbrack: Pos,
    mark: usize,
    rbrack: Pos,
) -> ExprId {
    if let Some(&[index]) = p.exprs.get(mark..) {
        p.exprs.truncate(mark);
        return p.expr(IndexExpr {
            x,
            lbrack,
            index,
            rbrack,
        });
    }
    let indices = commit(&mut p.tree, &mut p.exprs, mark);
    p.expr(IndexListExpr {
        x,
        lbrack,
        indices,
        rbrack,
    })
}

/// Reads `*T`.
fn parse_pointer_type(p: &mut Parser<'_>) -> ExprId {
    let star = p.expect(Token::Mul);
    let x = parse_type(p);
    p.expr(StarExpr { star, x })
}

/// Reads the `...T` of a variadic parameter.
pub fn parse_dots_type(p: &mut Parser<'_>) -> ExprId {
    let ellipsis = p.expect(Token::Ellipsis);
    let elt = Some(parse_type(p));
    p.expr(Ellipsis { ellipsis, elt })
}

/// Reads a function type from its `func` keyword. Type parameters there
/// are read and are an error.
pub fn parse_func_type(p: &mut Parser<'_>) -> Id<FuncType> {
    let func_pos = p.expect(Token::Func);
    if p.tok == Token::Lbrack
        && let Some(type_params) = parse_type_parameters(p)
    {
        let opening = p.tree.get(type_params).opening;
        p.error(opening, "function type must have no type parameters");
    }
    let params = parse_params(p);
    let results = parse_results(p);
    p.tree.push(FuncType {
        func_pos,
        type_params: None,
        params,
        results,
    })
}

/// Reads `map[K]V`.
fn parse_map_type(p: &mut Parser<'_>) -> ExprId {
    let map_pos = p.expect(Token::Map);
    p.expect(Token::Lbrack);
    let key = parse_type(p);
    p.expect(Token::Rbrack);
    let value = parse_type(p);
    p.expr(MapType {
        map_pos,
        key,
        value,
    })
}

/// Reads `chan T`, `chan<- T` or `<-chan T`.
fn parse_chan_type(p: &mut Parser<'_>) -> ExprId {
    let begin = p.pos;
    let mut dir = ChanDir::Both;
    let mut arrow = Pos::NONE;
    if p.tok == Token::Chan {
        p.next();
        if p.tok == Token::Arrow {
            arrow = p.pos;
            p.next();
            dir = ChanDir::Send;
        }
    } else {
        arrow = p.expect(Token::Arrow);
        p.expect(Token::Chan);
        dir = ChanDir::Recv;
    }
    let value = parse_type(p);
    p.expr(ChanType {
        begin,
        arrow,
        dir,
        value,
    })
}

/// Reads type arguments up to the `]`, onto the list under construction.
pub fn parse_type_args(p: &mut Parser<'_>) {
    while p.tok != Token::Rbrack && p.tok != Token::Eof {
        let ty = parse_type(p);
        p.exprs.push(ty);
        if !p.at_comma("type argument list", Token::Rbrack) {
            break;
        }
        p.next();
    }
}

/// Reads the type arguments after the generic type `ty`.
pub fn parse_type_instance(p: &mut Parser<'_>, ty: ExprId) -> ExprId {
    let opening = p.expect(Token::Lbrack);
    let mark = p.exprs.len();
    p.expr_lev += 1;
    parse_type_args(p);
    p.expr_lev -= 1;
    let closing = p.expect(Token::Rbrack);
    if p.exprs.len() == mark {
        p.error_expected(closing, "type argument list");
        let index = p.expr(BadExpr {
            from: opening.plus(1),
            to: closing,
        });
        return p.expr(IndexExpr {
            x: ty,
            lbrack: opening,
            index,
            rbrack: closing,
        });
    }
    pack_index_expr(p, ty, opening, mark, closing)
}

/// Reads a type if one starts at the current token.
pub fn try_ident_or_type(p: &mut Parser<'_>) -> Option<ExprId> {
    p.enter();
    let tok = p.tok;
    let ty = if tok == Token::Ident {
        parse_qualified_ident(p, None)
    } else if tok == Token::Lbrack {
        let lbrack = p.expect(Token::Lbrack);
        parse_array_type(p, lbrack, None)
    } else if tok == Token::Struct {
        parse_struct_type(p)
    } else if tok == Token::Mul {
        parse_pointer_type(p)
    } else if tok == Token::Func {
        parse_func_type(p).into()
    } else if tok == Token::Interface {
        parse_interface_type(p)
    } else if tok == Token::Map {
        parse_map_type(p)
    } else if matches!(tok, Token::Chan | Token::Arrow) {
        parse_chan_type(p)
    } else if tok == Token::Lparen {
        let lparen = p.pos;
        p.next();
        let x = parse_type(p);
        let rparen = p.expect(Token::Rparen);
        p.expr(ParenExpr { lparen, x, rparen })
    } else {
        p.leave();
        return None;
    };
    p.leave();
    Some(ty)
}
