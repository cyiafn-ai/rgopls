//! Parameter, result and type parameter lists.
//!
//! A list is read in two passes, as in Go. `a, b int` and `a, b` look the
//! same until the list ends: whether an identifier is a name or a type
//! depends on what else the list holds.

use super::sets::expr_end;
use super::state::{Param, Parser, commit};
use super::structs::{embedded_elem, field_list};
use super::types::{
    parse_array_field_or_type_instance, parse_dots_type, parse_ident, parse_qualified_ident,
    parse_type, try_ident_or_type,
};
use crate::ast::{BadExpr, Expr, ExprId, Field, FieldList, Id, Ident, Pos};
use crate::token::Token;

/// What a list of parameters holds, counted while it is read.
#[derive(Clone, Copy)]
struct Shape {
    /// Where the pending parameters start in the parser's list.
    mark: usize,
    /// How many parameters have a name and a type.
    named: usize,
    /// How many parameters have a type.
    typed: usize,
    /// Whether this is a type parameter list.
    tparams: bool,
    /// Where the list starts, for errors.
    pos0: Pos,
}

/// Whether `tok` starts a type that is not a plain name.
const fn starts_type(tok: Token) -> bool {
    use Token as T;
    matches!(
        tok,
        T::Mul | T::Arrow | T::Func | T::Chan | T::Map | T::Struct | T::Interface | T::Lparen
    )
}

/// Reads one parameter. `name` is its first identifier if the caller has
/// read it, and `type_sets_ok` says whether its type may be a type set.
fn parse_param_decl(p: &mut Parser<'_>, name: Option<Id<Ident>>, type_sets_ok: bool) -> Param {
    let mut param = Param {
        name: None,
        ty: None,
    };
    if name.is_some() || p.tok == Token::Ident {
        let name = name.unwrap_or_else(|| parse_ident(p));
        param.name = Some(name);
        after_param_name(p, name, type_sets_ok, &mut param);
    } else if type_sets_ok && p.tok == Token::Tilde {
        param.ty = Some(embedded_elem(p, None));
    } else if starts_type(p.tok) || p.tok == Token::Lbrack {
        param.ty = Some(parse_type(p));
    } else if p.tok == Token::Ellipsis {
        param.ty = Some(parse_dots_type(p));
    } else {
        p.error_expected(p.pos, "')'");
        p.advance(expr_end);
    }
    // A `|` goes on with a type set, except after `...T`.
    if type_sets_ok
        && p.tok == Token::Or
        && let Some(ty) = param.ty
        && !matches!(ty.kind(), Expr::Ellipsis(_))
    {
        param.ty = Some(embedded_elem(p, Some(ty)));
    }
    param
}

/// Reads what follows the first identifier `name` of a parameter into
/// `param`.
fn after_param_name(p: &mut Parser<'_>, name: Id<Ident>, type_sets_ok: bool, param: &mut Param) {
    let tok = p.tok;
    if tok == Token::Lbrack {
        *param = parse_array_field_or_type_instance(p, name);
    } else if tok == Token::Ellipsis {
        param.ty = Some(parse_dots_type(p));
    } else if tok == Token::Period {
        param.ty = Some(parse_qualified_ident(p, Some(name)));
        param.name = None;
    } else if tok == Token::Tilde && type_sets_ok {
        param.ty = Some(embedded_elem(p, None));
    } else if tok == Token::Or && type_sets_ok {
        param.ty = Some(embedded_elem(p, Some(name.into())));
        param.name = None;
    } else if tok == Token::Ident || starts_type(tok) {
        param.ty = Some(parse_type(p));
    }
}

/// Reads the parameters up to `closing` onto the parser's list, and counts
/// what they hold.
fn collect(
    p: &mut Parser<'_>,
    mut name0: Option<Id<Ident>>,
    mut typ0: Option<ExprId>,
    closing: Token,
) -> Shape {
    let tparams = closing == Token::Rbrack;
    let pos0 = match (name0, typ0) {
        (Some(name), _) => p.tree.pos(name),
        (None, Some(ty)) => p.tree.pos(ty),
        (None, None) => p.pos,
    };
    let mut shape = Shape {
        mark: p.params.len(),
        named: 0,
        typed: 0,
        tparams,
        pos0,
    };
    while name0.is_some() || (p.tok != closing && p.tok != Token::Eof) {
        let param = if let Some(ty) = typ0 {
            let ty = if tparams {
                embedded_elem(p, Some(ty))
            } else {
                ty
            };
            Param {
                name: name0,
                ty: Some(ty),
            }
        } else {
            parse_param_decl(p, name0, tparams)
        };
        name0 = None;
        typ0 = None;
        if param.name.is_some() || param.ty.is_some() {
            p.params.push(param);
            shape.named += usize::from(param.name.is_some() && param.ty.is_some());
            shape.typed += usize::from(param.ty.is_some());
        }
        if !p.at_comma("parameter list", closing) {
            break;
        }
        p.next();
    }
    shape
}

/// The message for a list where a name or a type is missing: `typed` says
/// whether the parameters without a name are the ones with a type.
fn missing_message(shape: Shape, len: usize) -> String {
    let message = match (shape.named == shape.typed, shape.tparams) {
        (true, true) => "missing type constraint",
        (true, false) => "missing parameter type",
        (false, false) => "missing parameter name",
        (false, true) if len == 1 => "missing type parameter name or invalid array length",
        (false, true) => "missing type parameter name",
    };
    message.to_owned()
}

/// Makes the names of a list without a named parameter into types. In a
/// type parameter list that is an error.
fn names_to_types(p: &mut Parser<'_>, shape: Shape) {
    let pending = p.params.get_mut(shape.mark..).unwrap_or_default();
    let len = pending.len();
    for param in pending {
        if let Some(name) = param.name.take() {
            param.ty = Some(name.into());
        }
    }
    if shape.tparams {
        // With no type at all the error is at the closing bracket, else
        // at the start of the list.
        let pos = if shape.typed == 0 { p.pos } else { shape.pos0 };
        p.error(pos, missing_message(shape, len));
    }
}

/// Gives every parameter of a list with some named ones a name and a
/// type: a type goes to the names before it, and a type alone gets the
/// name `_`. Either is an error.
fn distribute_types(p: &mut Parser<'_>, shape: Shape) {
    let len = p.params.len() - shape.mark;
    let mut error_pos = Pos::NONE;
    let mut ty = None;
    for index in (shape.mark..p.params.len()).rev() {
        let Some(mut param) = p.params.get(index).copied() else {
            continue;
        };
        if let Some(own) = param.ty {
            ty = Some(own);
            if param.name.is_none() {
                error_pos = p.tree.pos(own);
                let pos = error_pos;
                param.name = Some(p.tree.push(Ident { pos, len: 0 }));
            }
        } else if ty.is_some() {
            param.ty = ty;
        } else {
            error_pos = param.name.map_or(Pos::NONE, |name| p.tree.pos(name));
            param.ty = Some(p.expr(BadExpr {
                from: error_pos,
                to: p.pos,
            }));
        }
        if let Some(slot) = p.params.get_mut(index) {
            *slot = param;
        }
    }
    if error_pos.is_valid() {
        // With a type missing the error is at the closing bracket, else
        // at the leftmost parameter that lacks a name.
        let pos = if shape.named == shape.typed {
            p.pos
        } else {
            error_pos
        };
        p.error(pos, missing_message(shape, len));
    }
}

/// Reports `...` where it may not be, once for the list, and makes each
/// such type a bad expression. `dddok` says whether the last parameter
/// may be variadic.
fn check_dots(p: &mut Parser<'_>, mark: usize, dddok: bool) {
    let mut reported = false;
    let last = p.params.len().saturating_sub(1);
    for index in mark..p.params.len() {
        let ty = p.params.get(index).and_then(|param| param.ty);
        let Some(Expr::Ellipsis(dots)) = ty.map(ExprId::kind) else {
            continue;
        };
        if dddok && index == last {
            continue;
        }
        let ellipsis = p.tree.get(dots).ellipsis;
        if !reported {
            reported = true;
            let message = if dddok {
                "can only use ... with final parameter"
            } else {
                "invalid use of ..."
            };
            p.error(ellipsis, message);
        }
        let to = p.tree.end(dots);
        let bad = p.expr(BadExpr { from: ellipsis, to });
        if let Some(param) = p.params.get_mut(index) {
            param.ty = Some(bad);
        }
    }
}

/// Makes fields of the pending parameters from `mark` on: one for each
/// type in a list without names, else one for each run of names that
/// share a type.
fn build_fields(p: &mut Parser<'_>, shape: Shape) {
    let mut names = p.idents.len();
    let mut current = None;
    for index in shape.mark..p.params.len() {
        let Some(param) = p.params.get(index).copied() else {
            continue;
        };
        if (shape.named == 0 || param.ty != current)
            && let Some(ty) = current
        {
            push_field(p, names, ty);
            names = p.idents.len();
        }
        current = param.ty;
        p.idents.extend(param.name);
    }
    if let Some(ty) = current {
        push_field(p, names, ty);
    }
    p.params.truncate(shape.mark);
}

/// Adds the field of type `ty` whose names are the pending identifiers
/// from `names` on.
fn push_field(p: &mut Parser<'_>, names: usize, ty: ExprId) {
    let names = commit(&mut p.tree, &mut p.idents, names);
    p.fields.push(Field {
        names,
        ty,
        ..Field::default()
    });
}

/// Reads a parameter list up to `closing` and pushes its fields on the
/// parser's field list. The list starts with the name `name0` and the
/// type `typ0` if the caller has read them.
pub fn parse_parameter_list(
    p: &mut Parser<'_>,
    name0: Option<Id<Ident>>,
    typ0: Option<ExprId>,
    closing: Token,
    dddok: bool,
) {
    let shape = collect(p, name0, typ0, closing);
    let len = p.params.len() - shape.mark;
    if len == 0 {
        return;
    }
    if shape.named == 0 {
        names_to_types(p, shape);
    } else if shape.named != len {
        distribute_types(p, shape);
    }
    check_dots(p, shape.mark, dddok);
    build_fields(p, shape);
}

/// Reads a type parameter list in brackets. An empty one is an error and
/// gives no list.
pub fn parse_type_parameters(p: &mut Parser<'_>) -> Option<Id<FieldList>> {
    let lbrack = p.expect(Token::Lbrack);
    let mark = p.fields.len();
    if p.tok != Token::Rbrack {
        parse_parameter_list(p, None, None, Token::Rbrack, false);
    }
    let rbrack = p.expect(Token::Rbrack);
    if p.fields.len() == mark {
        p.error(rbrack, "empty type parameter list");
        return None;
    }
    Some(field_list(p, lbrack, mark, rbrack))
}

/// Reads a parameter list in parentheses. `dddok` says whether the last
/// parameter may be variadic.
fn parenthesized(p: &mut Parser<'_>, dddok: bool) -> Id<FieldList> {
    let lparen = p.expect(Token::Lparen);
    let mark = p.fields.len();
    if p.tok != Token::Rparen {
        parse_parameter_list(p, None, None, Token::Rparen, dddok);
    }
    let rparen = p.expect(Token::Rparen);
    field_list(p, lparen, mark, rparen)
}

/// Reads the parameters of a function.
pub fn parse_params(p: &mut Parser<'_>) -> Id<FieldList> {
    parenthesized(p, true)
}

/// Reads the results of a function, if it has any: a list in parentheses
/// or one type.
pub fn parse_results(p: &mut Parser<'_>) -> Option<Id<FieldList>> {
    if p.tok == Token::Lparen {
        return Some(parenthesized(p, false));
    }
    let ty = try_ident_or_type(p)?;
    let mark = p.fields.len();
    p.fields.push(Field {
        ty,
        ..Field::default()
    });
    Some(field_list(p, Pos::NONE, mark, Pos::NONE))
}
