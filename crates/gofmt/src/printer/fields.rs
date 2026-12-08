//! The fields of a struct type and the methods and elements of an
//! interface type.

use gosyntax::ast::{Expr, ExprId, Field, FieldList, Id, Ident};
use gosyntax::token::Token;

use super::comments::{comment_before, set_comment};
use super::exprs::expr;
use super::items::{set_pos, space, token};
use super::lists::{ident_list, linebreak};
use super::params::signature;
use super::size::node_size;
use super::space::Space;
use super::{LineMark, Printer};

/// Go's `isOneLineFieldList`: whether `list` is one field without a tag
/// or a comment that is short enough for one line with its braces.
fn is_one_line_field_list(p: &mut Printer<'_>, list: &[Field]) -> bool {
    const MAX_SIZE: usize = 30;
    let [field] = list else {
        return false;
    };
    if field.tag.is_some() || field.comment.is_some() {
        return false;
    }
    // One for the blank between the names and the type.
    let names = usize::from(!field.names.is_empty());
    names + node_size(p, field.ty.into(), MAX_SIZE) <= MAX_SIZE
}

/// Prints the method `name` of an interface with the signature `ty`.
fn method(p: &mut Printer<'_>, name: Id<Ident>, ty: ExprId) {
    expr(p, name.into());
    if let Expr::FuncType(sig) = ty.kind() {
        // Without `func`.
        signature(p, p.source.tree.get(sig));
    }
}

/// Prints the one field of a struct or an interface type that is
/// written on one line.
fn one_line(p: &mut Printer<'_>, field: Field, is_struct: bool) {
    let names = p.source.tree.list(field.names);
    if !is_struct {
        match names.first() {
            Some(&name) => method(p, name, field.ty),
            None => expr(p, field.ty),
        }
        return;
    }
    for (at, &name) in names.iter().enumerate() {
        if at > 0 {
            token(p, Token::Comma);
            space(p, Space::Blank);
        }
        expr(p, name.into());
    }
    if !names.is_empty() {
        space(p, Space::Blank);
    }
    expr(p, field.ty);
}

/// Prints one field of a struct type on a line of its own. `sep` is
/// between its names, its type, its tag and its comment.
fn struct_field(p: &mut Printer<'_>, field: Field, sep: Space) {
    let names = p.source.tree.list(field.names);
    // How many cells are missing before the comment.
    let mut extra_tabs = if names.is_empty() {
        2
    } else {
        ident_list(p, names, false);
        space(p, sep);
        1
    };
    expr(p, field.ty);
    if let Some(tag) = field.tag {
        if !names.is_empty() && sep == Space::Vtab {
            space(p, sep);
        }
        space(p, sep);
        expr(p, tag.into());
        extra_tabs = 0;
    }
    if field.comment.is_some() {
        for _ in 0..extra_tabs {
            space(p, sep);
        }
        set_comment(p, field.comment);
    }
}

/// Go's `fieldList`: the braces of a struct type (`is_struct`) or an
/// interface type and what is between them.
pub fn field_list(p: &mut Printer<'_>, fields: FieldList, is_struct: bool) {
    let tree = p.source.tree;
    let (lbrace, rbrace) = (fields.opening, fields.closing);
    let list = tree.list(fields.list);
    let has_comments = comment_before(p, p.pos_for(rbrace));
    let one_line_source =
        lbrace.is_valid() && rbrace.is_valid() && p.line_for(lbrace) == p.line_for(rbrace);
    if !has_comments && one_line_source && (list.is_empty() || is_one_line_field_list(p, list)) {
        // No blank is between the keyword and empty braces.
        set_pos(p, lbrace);
        token(p, Token::Lbrace);
        if let Some(&field) = list.first() {
            space(p, Space::Blank);
            one_line(p, field, is_struct);
            space(p, Space::Blank);
        }
        set_pos(p, rbrace);
        token(p, Token::Rbrace);
        return;
    }
    space(p, Space::Blank);
    set_pos(p, lbrace);
    token(p, Token::Lbrace);
    space(p, Space::Indent);
    if has_comments || !list.is_empty() {
        space(p, Space::Formfeed);
    }
    // The cells of one field line up with nothing.
    let sep = if list.len() == 1 {
        Space::Blank
    } else {
        Space::Vtab
    };
    let mut mark = LineMark::default();
    for (at, &field) in list.iter().enumerate() {
        if at > 0 {
            let line = p.line_for(tree.pos(fields.list.id(at)));
            let new_section = p.lines_from(&mut mark) > 0;
            linebreak(p, line, 1, Space::Ignore, new_section);
        }
        set_comment(p, field.doc);
        p.record_line(&mut mark);
        if is_struct {
            struct_field(p, field, sep);
            continue;
        }
        match tree.list(field.names).first() {
            Some(&name) => method(p, name, field.ty),
            None => expr(p, field.ty),
        }
        set_comment(p, field.comment);
    }
    space(p, Space::Unindent);
    space(p, Space::Formfeed);
    set_pos(p, rbrace);
    token(p, Token::Rbrace);
}
