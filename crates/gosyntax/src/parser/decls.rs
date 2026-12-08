//! Declarations and the source file.

use super::Mode;
use super::exprs::{parse_binary_expr, parse_list, parse_primary_expr};
use super::generic::extract_name;
use super::params::{parse_parameter_list, parse_params, parse_results, parse_type_parameters};
use super::sets::{decl_start, expr_end};
use super::state::{Parser, commit};
use super::stmts::parse_body;
use super::structs::field_list;
use super::types::{
    parse_array_type, parse_ident, parse_ident_list, parse_type, try_ident_or_type,
};
use crate::ast::{
    BadDecl, BasicLit, CommentGroup, DeclId, ExprId, File, FuncDecl, FuncType, GenDecl, Id, Ident,
    ImportSpec, Pos, SpecId, TypeSpec, ValueSpec,
};
use crate::token::{LOWEST_PRECEDENCE, Token};

/// Reads one spec of a declaration. It gets the comment above the spec
/// and the keyword of the declaration.
type SpecParser = fn(&mut Parser<'_>, Option<Id<CommentGroup>>, Token) -> SpecId;

/// Reads the spec of an `import` declaration. A missing path is an error
/// and an empty literal.
fn parse_import_spec(p: &mut Parser<'_>, doc: Option<Id<CommentGroup>>, _keyword: Token) -> SpecId {
    let mut name = None;
    if p.tok == Token::Ident {
        name = Some(parse_ident(p));
    } else if p.tok == Token::Period {
        name = Some(p.tree.push(Ident { pos: p.pos, len: 1 }));
        p.next();
    }
    let pos = p.pos;
    let mut end = pos;
    if p.tok == Token::String {
        end = p.end();
        p.next();
    } else if p.tok.is_literal() {
        p.error(pos, "import path must be a string");
        p.next();
    } else {
        p.error(pos, "missing import path");
        p.advance(expr_end);
    }
    let comment = p.expect_semi();
    let kind = Token::String;
    let path = p.tree.push(BasicLit { pos, end, kind });
    let spec = ImportSpec {
        doc,
        name,
        path,
        comment,
    };
    p.tree.push(spec).into()
}

/// Reads the spec of a `const` or `var` declaration. To go on after a
/// mistake, a constant may lack its value and a variable its type.
fn parse_value_spec(p: &mut Parser<'_>, doc: Option<Id<CommentGroup>>, keyword: Token) -> SpecId {
    let names = parse_ident_list(p);
    let ty = if keyword == Token::Var {
        (p.tok != Token::Assign).then(|| parse_type(p))
    } else if matches!(p.tok, Token::Eof | Token::Semicolon | Token::Rparen) {
        None
    } else {
        try_ident_or_type(p)
    };
    let mark = if p.tok == Token::Assign {
        p.next();
        parse_list(p, true)
    } else {
        p.exprs.len()
    };
    let comment = p.expect_semi();
    let values = commit(&mut p.tree, &mut p.exprs, mark);
    let spec = ValueSpec {
        doc,
        names,
        ty,
        values,
        comment,
    };
    p.tree.push(spec).into()
}

/// Reads the `=` of an alias declaration, if there is one, and the type.
fn parse_alias_and_type(p: &mut Parser<'_>, spec: &mut TypeSpec) {
    if p.tok == Token::Assign {
        spec.assign = p.pos;
        p.next();
    }
    spec.ty = parse_type(p);
}

/// Reads the rest of a generic type declaration: the type parameters
/// after `name0` and `typ0`, and the type.
fn parse_generic_type(
    p: &mut Parser<'_>,
    spec: &mut TypeSpec,
    opening: Pos,
    name0: Id<Ident>,
    typ0: Option<ExprId>,
) {
    let mark = p.fields.len();
    parse_parameter_list(p, Some(name0), typ0, Token::Rbrack, false);
    let closing = p.expect(Token::Rbrack);
    spec.type_params = Some(field_list(p, opening, mark, closing));
    parse_alias_and_type(p, spec);
}

/// Reads what follows `name [` and an identifier in a type declaration:
/// an array type or a type parameter list.
///
/// A bound may start with `[`, as in `P []E`, where `P[]` is no
/// expression. An index or slice expression is no array length either, so
/// a `[` after the name starts a bound. Anything else is read as an
/// expression and then taken apart.
fn parse_array_or_generic(p: &mut Parser<'_>, spec: &mut TypeSpec, lbrack: Pos) {
    let ident = parse_ident(p);
    let mut x = ExprId::from(ident);
    if p.tok != Token::Lbrack {
        p.expr_lev += 1;
        let lhs = parse_primary_expr(p, Some(x));
        x = parse_binary_expr(p, Some(lhs), LOWEST_PRECEDENCE + 1);
        p.expr_lev -= 1;
    }
    // A lone name before `]` is an array length. A type that could also
    // be an expression is a type parameter's bound before a comma.
    let split = extract_name(p, x, p.tok == Token::Comma);
    match split {
        Some(split) if split.ty.is_some() || p.tok != Token::Rbrack => {
            parse_generic_type(p, spec, lbrack, split.name, split.ty);
        }
        _ => spec.ty = parse_array_type(p, lbrack, Some(x)),
    }
}

/// Reads the spec of a `type` declaration.
fn parse_type_spec(p: &mut Parser<'_>, doc: Option<Id<CommentGroup>>, _keyword: Token) -> SpecId {
    let name = parse_ident(p);
    let mut spec = TypeSpec {
        doc,
        name,
        ..TypeSpec::default()
    };
    if p.tok == Token::Lbrack {
        let lbrack = p.pos;
        p.next();
        if p.tok == Token::Ident {
            parse_array_or_generic(p, &mut spec, lbrack);
        } else {
            spec.ty = parse_array_type(p, lbrack, None);
        }
    } else {
        parse_alias_and_type(p, &mut spec);
    }
    spec.comment = p.expect_semi();
    p.tree.push(spec).into()
}

/// Reads an `import`, `const`, `type` or `var` declaration, whose specs
/// `spec` reads.
fn parse_gen_decl(p: &mut Parser<'_>, tok: Token, spec: SpecParser) -> DeclId {
    let doc = p.lead_comment;
    let tok_pos = p.expect(tok);
    let mark = p.specs.len();
    let (mut lparen, mut rparen) = (Pos::NONE, Pos::NONE);
    if p.tok == Token::Lparen {
        lparen = p.pos;
        p.next();
        while !matches!(p.tok, Token::Rparen | Token::Eof) {
            let one = spec(p, p.lead_comment, tok);
            p.specs.push(one);
        }
        rparen = p.expect(Token::Rparen);
        p.expect_semi();
    } else {
        let one = spec(p, None, tok);
        p.specs.push(one);
    }
    let specs = commit(&mut p.tree, &mut p.specs, mark);
    let decl = GenDecl {
        doc,
        tok_pos,
        tok,
        lparen,
        specs,
        rparen,
    };
    p.tree.push(decl).into()
}

/// Reads the body of a function declaration, if it has one, and the
/// semicolon after it.
fn parse_func_body(p: &mut Parser<'_>) -> Option<Id<crate::ast::BlockStmt>> {
    if p.tok == Token::Semicolon {
        p.next();
        if p.tok != Token::Lbrace {
            return None;
        }
        // The opening brace of the body is on the next line.
        p.error(p.pos, "unexpected semicolon or newline before {");
    }
    let body = (p.tok == Token::Lbrace).then(|| parse_body(p));
    p.expect_semi();
    body
}

/// Reads a function or method declaration.
fn parse_func_decl(p: &mut Parser<'_>) -> DeclId {
    let doc = p.lead_comment;
    let func_pos = p.expect(Token::Func);
    let recv = (p.tok == Token::Lparen).then(|| parse_params(p));
    let name = parse_ident(p);
    let type_params = if p.tok == Token::Lbrack {
        parse_type_parameters(p)
    } else {
        None
    };
    let params = parse_params(p);
    let results = parse_results(p);
    let body = parse_func_body(p);
    let ty = p.tree.push(FuncType {
        func_pos,
        type_params,
        params,
        results,
    });
    let decl = FuncDecl {
        doc,
        recv,
        name,
        ty,
        body,
    };
    p.tree.push(decl).into()
}

/// Reads a declaration. Anything else is an error and a bad declaration
/// up to the next token `sync` accepts.
pub fn parse_decl(p: &mut Parser<'_>, sync: fn(Token) -> bool) -> DeclId {
    let spec: SpecParser = if p.tok == Token::Import {
        parse_import_spec
    } else if matches!(p.tok, Token::Const | Token::Var) {
        parse_value_spec
    } else if p.tok == Token::Type {
        parse_type_spec
    } else if p.tok == Token::Func {
        return parse_func_decl(p);
    } else {
        let from = p.pos;
        p.error_expected(from, "declaration");
        p.advance(sync);
        let to = p.pos;
        return p.tree.push(BadDecl { from, to }).into();
    };
    parse_gen_decl(p, p.tok, spec)
}

/// Reads the declarations after the package clause, as far as the mode
/// asks for.
fn parse_decls(p: &mut Parser<'_>) -> Vec<DeclId> {
    let mut decls = Vec::new();
    if p.mode.has(Mode::PACKAGE_CLAUSE_ONLY) {
        return decls;
    }
    while p.tok == Token::Import {
        decls.push(parse_gen_decl(p, Token::Import, parse_import_spec));
    }
    if p.mode.has(Mode::IMPORTS_ONLY) {
        return decls;
    }
    let mut prev = Token::Import;
    while p.tok != Token::Eof {
        // Accept later import declarations, but complain.
        if p.tok == Token::Import && prev != Token::Import {
            p.error(p.pos, "imports must appear before other declarations");
        }
        prev = p.tok;
        decls.push(parse_decl(p, decl_start));
    }
    decls
}

/// Reads a source file. A source with a mistake in or before its package
/// clause is likely not Go at all, and gives no file.
pub fn parse_file(p: &mut Parser<'_>) -> Option<File> {
    if p.error_count() != 0 {
        return None;
    }
    let doc = p.lead_comment;
    let package_pos = p.expect(Token::Package);
    let blank = p.tok != Token::Ident || p.text() == b"_";
    let name = parse_ident(p);
    if blank && p.mode.has(Mode::DECLARATION_ERRORS) {
        p.error(p.pos, "invalid package name _");
    }
    p.expect_semi();
    if p.error_count() != 0 {
        return None;
    }
    let decls = parse_decls(p);
    let decls = p.tree.push_list(&decls);
    Some(File {
        doc,
        package_pos,
        name: Some(name),
        decls,
        start: Pos::NONE,
        end: Pos::NONE,
    })
}
