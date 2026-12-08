//! Struct and interface types, and their fields.

use super::exprs::parse_expr;
use super::params::{parse_parameter_list, parse_params, parse_results};
use super::sets::expr_end;
use super::state::{Parser, commit};
use super::types::{
    pack_index_expr, parse_array_field_or_type_instance, parse_ident, parse_qualified_ident,
    parse_type, parse_type_args, parse_type_instance, parse_type_name, try_ident_or_type,
};
use crate::ast::{
    BasicLit, BinaryExpr, Expr, ExprId, Field, FieldList, FuncType, Id, Ident, InterfaceType, Pos,
    StarExpr, StructType, UnaryExpr,
};
use crate::token::Token;

/// A field that has only a type so far.
fn field_of(ty: ExprId) -> Field {
    Field {
        ty,
        ..Field::default()
    }
}

/// Reads one field declaration of a struct, with its semicolon. The caller
/// has seen its first token: an identifier, a `*` or a `(`.
fn parse_field_decl(p: &mut Parser<'_>) -> Field {
    let doc = p.lead_comment;
    let mark = p.idents.len();
    let ty = if p.tok == Token::Ident {
        named_or_embedded_field(p)
    } else if p.tok == Token::Mul {
        let star = p.pos;
        p.next();
        let x = if p.tok == Token::Lparen {
            parenthesized_embedded(p, false)
        } else {
            parse_qualified_ident(p, None)
        };
        p.expr(StarExpr { star, x })
    } else {
        parenthesized_embedded(p, true)
    };
    let tag = (p.tok == Token::String).then(|| {
        let tag = p.tree.push(BasicLit {
            pos: p.pos,
            end: p.end(),
            kind: Token::String,
        });
        p.next();
        tag
    });
    let comment = p.expect_semi();
    let names = commit(&mut p.tree, &mut p.idents, mark);
    Field {
        doc,
        names,
        ty,
        tag,
        comment,
    }
}

/// Reads a field that starts with an identifier: names and a type, or an
/// embedded type. The names go on the list under construction.
fn named_or_embedded_field(p: &mut Parser<'_>) -> ExprId {
    let name = parse_ident(p);
    if p.tok == Token::Period {
        return parse_qualified_ident(p, Some(name));
    }
    if matches!(p.tok, Token::String | Token::Semicolon | Token::Rbrace) {
        return name.into();
    }
    let mark = p.idents.len();
    p.idents.push(name);
    while p.tok == Token::Comma {
        p.next();
        let more = parse_ident(p);
        p.idents.push(more);
    }
    if p.idents.len() - mark > 1 || p.tok != Token::Lbrack {
        return parse_type(p);
    }
    // `name [` starts an array type or the arguments of an embedded
    // generic type.
    let field = parse_array_field_or_type_instance(p, name);
    if field.name.is_none() {
        p.idents.truncate(mark);
    }
    field.ty.unwrap_or_else(|| name.into())
}

/// Reads an embedded type in parentheses, which is an error, from its
/// `(`. `star_inside` says whether a `*` may follow the `(`.
fn parenthesized_embedded(p: &mut Parser<'_>, star_inside: bool) -> ExprId {
    p.error(p.pos, "cannot parenthesize embedded type");
    p.next();
    let ty = if star_inside && p.tok == Token::Mul {
        let star = p.pos;
        p.next();
        let x = parse_qualified_ident(p, None);
        p.expr(StarExpr { star, x })
    } else {
        parse_qualified_ident(p, None)
    };
    if p.tok == Token::Rparen {
        p.next();
    }
    ty
}

/// Reads a struct type from its `struct` keyword.
pub fn parse_struct_type(p: &mut Parser<'_>) -> ExprId {
    let struct_pos = p.expect(Token::Struct);
    let opening = p.expect(Token::Lbrace);
    let mark = p.fields.len();
    while matches!(p.tok, Token::Ident | Token::Mul | Token::Lparen) {
        let field = parse_field_decl(p);
        p.fields.push(field);
    }
    let closing = p.expect(Token::Rbrace);
    let fields = field_list(p, opening, mark, closing);
    p.expr(StructType { struct_pos, fields })
}

/// Makes a field list of the fields from `mark` on of the list under
/// construction.
pub fn field_list(p: &mut Parser<'_>, opening: Pos, mark: usize, closing: Pos) -> Id<FieldList> {
    let list = commit(&mut p.tree, &mut p.fields, mark);
    p.tree.push(FieldList {
        opening,
        list,
        closing,
    })
}

/// Reads one method or embedded type of an interface, without what may
/// follow an embedded type.
fn parse_method_spec(p: &mut Parser<'_>) -> Field {
    let base = Field {
        doc: p.lead_comment,
        ..Field::default()
    };
    let x = parse_type_name(p, None);
    let Expr::Ident(ident) = x.kind() else {
        // An embedded, possibly instantiated, type from another package.
        let ty = if p.tok == Token::Lbrack {
            parse_type_instance(p, x)
        } else {
            x
        };
        return Field { ty, ..base };
    };
    if p.tok == Token::Lbrack {
        generic_method_or_instance(p, base, ident)
    } else if p.tok == Token::Lparen {
        method(p, base, ident)
    } else {
        Field { ty: x, ..base }
    }
}

/// Reads the signature of the method `name` of an interface into `base`.
fn method(p: &mut Parser<'_>, base: Field, name: Id<Ident>) -> Field {
    let params = parse_params(p);
    let results = parse_results(p);
    let ty = p.expr(FuncType {
        func_pos: Pos::NONE,
        type_params: None,
        params,
        results,
    });
    let mark = p.idents.len();
    p.idents.push(name);
    let names = commit(&mut p.tree, &mut p.idents, mark);
    Field { names, ty, ..base }
}

/// Reads what follows `ident [` in an interface: the type arguments of an
/// embedded type, or the type parameters of a method, which are an error.
fn generic_method_or_instance(p: &mut Parser<'_>, base: Field, ident: Id<Ident>) -> Field {
    let lbrack = p.pos;
    p.next();
    p.expr_lev += 1;
    let x = parse_expr(p);
    p.expr_lev -= 1;
    if let Expr::Ident(name0) = x.kind()
        && !matches!(p.tok, Token::Comma | Token::Rbrack)
    {
        // A method with type parameters: read them, and go on.
        let mark = p.fields.len();
        parse_parameter_list(p, Some(name0), None, Token::Rbrack, false);
        p.fields.truncate(mark);
        p.expect(Token::Rbrack);
        p.error(lbrack, "interface method must have no type parameters");
        return method(p, base, ident);
    }
    let mark = p.exprs.len();
    p.exprs.push(x);
    if p.at_comma("type argument list", Token::Rbrack) {
        p.expr_lev += 1;
        p.next();
        parse_type_args(p);
        p.expr_lev -= 1;
    }
    let rbrack = p.expect(Token::Rbrack);
    let ty = pack_index_expr(p, ident.into(), lbrack, mark, rbrack);
    Field { ty, ..base }
}

/// Reads the terms of a type set, joined by `|`. `x` is the first term if
/// the caller has read it.
pub fn embedded_elem(p: &mut Parser<'_>, x: Option<ExprId>) -> ExprId {
    let mut x = x.unwrap_or_else(|| embedded_term(p));
    while p.tok == Token::Or {
        let op_pos = p.pos;
        p.next();
        let y = embedded_term(p);
        x = p.expr(BinaryExpr {
            x,
            op_pos,
            op: Token::Or,
            y,
        });
    }
    x
}

/// Reads one term of a type set: a type, or `~` and a type.
fn embedded_term(p: &mut Parser<'_>) -> ExprId {
    if p.tok == Token::Tilde {
        let op_pos = p.pos;
        p.next();
        let x = parse_type(p);
        return p.expr(UnaryExpr {
            op_pos,
            op: Token::Tilde,
            x,
        });
    }
    try_ident_or_type(p).unwrap_or_else(|| {
        let pos = p.pos;
        p.error_expected(pos, "~ term or type");
        p.advance(expr_end);
        p.bad_expr(pos)
    })
}

/// Reads one element of an interface with its semicolon, if one starts
/// at the current token.
fn parse_interface_elem(p: &mut Parser<'_>) -> Option<Field> {
    let mut field = if p.tok == Token::Ident {
        let mut field = parse_method_spec(p);
        if field.names.is_empty() {
            field.ty = embedded_elem(p, Some(field.ty));
        }
        field
    } else if p.tok == Token::Tilde {
        field_of(embedded_elem(p, None))
    } else {
        let ty = try_ident_or_type(p)?;
        field_of(embedded_elem(p, Some(ty)))
    };
    field.comment = p.expect_semi();
    Some(field)
}

/// Reads an interface type from its `interface` keyword.
pub fn parse_interface_type(p: &mut Parser<'_>) -> ExprId {
    let interface_pos = p.expect(Token::Interface);
    let opening = p.expect(Token::Lbrace);
    let mark = p.fields.len();
    while let Some(field) = parse_interface_elem(p) {
        p.fields.push(field);
    }
    let closing = p.expect(Token::Rbrace);
    let methods = field_list(p, opening, mark, closing);
    p.expr(InterfaceType {
        interface_pos,
        methods,
    })
}
