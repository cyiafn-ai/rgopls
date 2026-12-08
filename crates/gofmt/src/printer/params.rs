//! Parameter lists and signatures.

use gosyntax::ast::{Expr, ExprId, FieldList, FuncType, Tree, unparen};
use gosyntax::token::Token;

use super::Printer;
use super::exprs::expr;
use super::items::{set_pos, space, token};
use super::lists::{ident_list, linebreak};
use super::space::Space;

/// Go's `paramMode`: which list `parameters` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamMode {
    /// The parameters, the results or the receiver of a function.
    Func,
    /// The type parameters of a function.
    FuncTypeParam,
    /// The type parameters of a type.
    TypeTypeParam,
}

/// Go's `isTypeElem`: whether `x` can only be a type element, not an
/// ordinary expression.
fn is_type_elem(tree: &Tree, x: ExprId) -> bool {
    let mut todo = vec![x];
    while let Some(x) = todo.pop() {
        let kind = x.kind();
        if let Expr::Unary(unary) = kind {
            if tree.get(unary).op == Token::Tilde {
                return true;
            }
        } else if let Expr::Binary(binary) = kind {
            let binary = tree.get(binary);
            todo.extend([binary.x, binary.y]);
        } else if let Expr::Paren(paren) = kind {
            todo.push(tree.get(paren).x);
        } else if matches!(
            kind,
            Expr::ArrayType(_)
                | Expr::StructType(_)
                | Expr::FuncType(_)
                | Expr::InterfaceType(_)
                | Expr::MapType(_)
                | Expr::ChanType(_)
        ) {
            return true;
        }
    }
    false
}

/// Go's `combinesWithName`: whether a name before `x` reads as one
/// expression with it, as `P *T` reads as the product of `P` and `T`.
fn combines_with_name(tree: &Tree, x: ExprId) -> bool {
    let mut x = x;
    loop {
        let kind = x.kind();
        if let Expr::Star(star) = kind {
            return !is_type_elem(tree, tree.get(star).x);
        } else if let Expr::Paren(paren) = kind {
            return !is_type_elem(tree, tree.get(paren).x);
        }
        let Expr::Binary(binary) = kind else {
            return false;
        };
        let binary = tree.get(binary);
        if is_type_elem(tree, binary.y) {
            return false;
        }
        x = binary.x;
    }
}

/// Go's `FieldList.NumFields`: the names of all fields, where a field
/// without a name counts as one.
fn num_fields(tree: &Tree, fields: FieldList) -> usize {
    let list = tree.list(fields.list);
    list.iter().map(|field| field.names.len().max(1)).sum()
}

/// Where a list of parameters is while it is printed.
struct Lines {
    /// The line of the source that the last parameter ends on.
    prev: usize,
    /// What the next line break does: indent, or nothing once a line
    /// break has indented.
    ws: Space,
}

/// The parameter at the index `at` of `fields`, after the comma and the
/// blank or line break that separate it from the one before it.
fn parameter(p: &mut Printer<'_>, fields: FieldList, at: usize, lines: &mut Lines) {
    let tree = p.source.tree;
    let id = fields.list.id(at);
    let par = tree.get(id);
    // The lines differ for several names or a type on a line of its own.
    let begin = p.line_for(tree.pos(id));
    let needs_linebreak = 0 < lines.prev && lines.prev < begin;
    lines.prev = p.line_for(tree.end(id));
    if at > 0 && !needs_linebreak {
        // A comma is where the parameter after it is, when that is on
        // the same line.
        set_pos(p, tree.pos(id));
    }
    if at > 0 {
        token(p, Token::Comma);
    }
    if needs_linebreak && linebreak(p, begin, 0, lines.ws, true) > 0 {
        lines.ws = Space::Ignore;
    } else if at > 0 {
        space(p, Space::Blank);
    }
    let names = tree.list(par.names);
    if !names.is_empty() {
        // The names indent a list of several lines only when no line
        // break has indented yet, and take that back.
        ident_list(p, names, lines.ws == Space::Indent);
        space(p, Space::Blank);
    }
    expr(p, unparen(tree, par.ty));
}

/// Go's `parameters`: a list of parameters in parentheses, or of type
/// parameters in brackets, with a line break where the source has one
/// between two of them.
pub fn parameters(p: &mut Printer<'_>, fields: FieldList, mode: ParamMode) {
    let tree = p.source.tree;
    let func = mode == ParamMode::Func;
    set_pos(p, fields.opening);
    token(p, if func { Token::Lparen } else { Token::Lbrack });
    let list = tree.list(fields.list);
    if let Some(only) = list.first() {
        let mut lines = Lines {
            prev: p.line_for(fields.opening),
            ws: Space::Indent,
        };
        for at in 0..list.len() {
            parameter(p, fields, at, &mut lines);
        }
        let closing = p.line_for(fields.closing);
        if 0 < lines.prev && lines.prev < closing {
            // The closing token is on a line of its own.
            token(p, Token::Comma);
            linebreak(p, closing, 0, Space::Ignore, true);
        } else if mode == ParamMode::TypeTypeParam
            && num_fields(tree, fields) == 1
            && combines_with_name(tree, unparen(tree, only.ty))
        {
            // `[P *T]` would read as an array length: `[P *T,]`.
            token(p, Token::Comma);
        }
        if lines.ws == Space::Ignore {
            space(p, Space::Unindent);
        }
    }
    set_pos(p, fields.closing);
    token(p, if func { Token::Rparen } else { Token::Rbrack });
}

/// Go's `signature`: the type parameters, parameters and results of a
/// function, without `func`.
pub fn signature(p: &mut Printer<'_>, sig: FuncType) {
    let tree = p.source.tree;
    if let Some(type_params) = sig.type_params {
        parameters(p, tree.get(type_params), ParamMode::FuncTypeParam);
    }
    parameters(p, tree.get(sig.params), ParamMode::Func);
    let Some(results) = sig.results.map(|results| tree.get(results)) else {
        return;
    };
    let count = num_fields(tree, results);
    if count == 0 {
        return;
    }
    space(p, Space::Blank);
    if let [only] = tree.list(results.list)
        && count == 1
        && only.names.is_empty()
    {
        // One result without a name has no parentheses.
        expr(p, unparen(tree, only.ty));
        return;
    }
    parameters(p, results, ParamMode::Func);
}
