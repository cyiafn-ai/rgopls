//! Declarations and the file.

use gosyntax::ast::{
    Decl, DeclId, FuncDecl, GenDecl, Id, ImportSpec, Pos, Spec, SpecId, Tree, TypeSpec, ValueSpec,
};
use gosyntax::token::Token;

use super::comments::set_comment;
use super::exprs::expr;
use super::items::{ident, literal, set_pos, space, text, token};
use super::lists::{Around, ListMode, expr_list, ident_list, linebreak};
use super::numbers::sanitize_import_path;
use super::params::{ParamMode, parameters, signature};
use super::size::{distance_from, func_body};
use super::space::Space;
use super::{LineMark, Printer};
use crate::imports::{Place, Slot};

/// The spec `spec` of a `const` or `var` declaration.
fn value_of(tree: &Tree, spec: SpecId) -> ValueSpec {
    match spec.kind() {
        Spec::Value(id) => tree.get(id),
        Spec::Import(_) | Spec::Type(_) => ValueSpec::default(),
    }
}

/// Go's `keepTypeColumn`: for each spec of a `const` or `var` group,
/// whether the cell for the type stays where the spec has no type. In a
/// run of specs with values, none of which has a type, the values move
/// into the cell of the type.
fn keep_type_column(tree: &Tree, specs: &[SpecId]) -> Vec<bool> {
    let mut keep = vec![false; specs.len()];
    let mut populate = |from: usize, to: usize, keep_type: bool| {
        if let Some(run) = keep.get_mut(from..to).filter(|_| keep_type) {
            run.fill(true);
        }
    };
    // The run of specs with values that is open: where it starts, and
    // whether one of its specs has a type.
    let mut run: Option<(usize, bool)> = None;
    for (at, &spec) in specs.iter().enumerate() {
        let spec = value_of(tree, spec);
        if spec.values.is_empty() {
            if let Some((start, keep_type)) = run.take() {
                populate(start, at, keep_type);
            }
        } else {
            let (_, keep_type) = run.get_or_insert((at, false));
            *keep_type |= spec.ty.is_some();
        }
    }
    if let Some((start, keep_type)) = run {
        populate(start, specs.len(), keep_type);
    }
    keep
}

/// Go's `valueSpec`: one spec of a `const` or `var` group of several,
/// with a cell each for the names, the type, the values and the comment.
fn value_spec(p: &mut Printer<'_>, s: ValueSpec, keep_type: bool) {
    let tree = p.source.tree;
    set_comment(p, s.doc);
    ident_list(p, tree.list(s.names), false);
    // How many cells are missing before the comment.
    let mut extra_tabs = 3;
    if s.ty.is_some() || keep_type {
        space(p, Space::Vtab);
        extra_tabs -= 1;
    }
    if let Some(ty) = s.ty {
        expr(p, ty);
    }
    if !s.values.is_empty() {
        space(p, Space::Vtab);
        token(p, Token::Assign);
        space(p, Space::Blank);
        expr_list(
            p,
            tree.list(s.values),
            1,
            ListMode::default(),
            Around::NOTHING,
        );
        extra_tabs -= 1;
    }
    if s.comment.is_some() {
        for _ in 0..extra_tabs {
            space(p, Space::Vtab);
        }
        set_comment(p, s.comment);
    }
}

/// An import spec. `place` is where sorting the imports put it: its
/// name and its path are both at the start of that place then.
fn import_spec(p: &mut Printer<'_>, s: ImportSpec, place: Option<Place>) {
    let tree = p.source.tree;
    set_comment(p, s.doc);
    if let Some(name) = s.name {
        set_pos(
            p,
            place.map_or_else(|| tree.get(name).pos, |place| place.start),
        );
        ident(p, name);
        space(p, Space::Blank);
    }
    let path = tree.get(s.path);
    set_pos(p, place.map_or(path.pos, |place| place.start));
    let value = path.value(p.source.src);
    literal(p, path, &sanitize_import_path(path.kind, &value));
    set_comment(p, s.comment);
    // Go's `EndPos`, which only sorting sets.
    set_pos(p, place.map_or(Pos::NONE, |place| place.end));
}

/// A `const` or `var` spec that is alone in its declaration. With
/// `do_indent`, names on several lines are indented after the first.
fn lone_value_spec(p: &mut Printer<'_>, s: ValueSpec, do_indent: bool) {
    let tree = p.source.tree;
    set_comment(p, s.doc);
    ident_list(p, tree.list(s.names), do_indent);
    if let Some(ty) = s.ty {
        space(p, Space::Blank);
        expr(p, ty);
    }
    if !s.values.is_empty() {
        space(p, Space::Blank);
        token(p, Token::Assign);
        space(p, Space::Blank);
        expr_list(
            p,
            tree.list(s.values),
            1,
            ListMode::default(),
            Around::NOTHING,
        );
    }
    set_comment(p, s.comment);
}

/// A type spec. In a group of several (`alone` not set) the name is a
/// cell.
fn type_spec(p: &mut Printer<'_>, s: TypeSpec, alone: bool) {
    let tree = p.source.tree;
    set_comment(p, s.doc);
    expr(p, s.name.into());
    if let Some(type_params) = s.type_params {
        parameters(p, tree.get(type_params), ParamMode::TypeTypeParam);
    }
    space(p, if alone { Space::Blank } else { Space::Vtab });
    if s.assign.is_valid() {
        token(p, Token::Assign);
        space(p, Space::Blank);
    }
    expr(p, s.ty);
    set_comment(p, s.comment);
}

/// Go's `spec`. `count` is the number of specs in the declaration.
pub fn spec(p: &mut Printer<'_>, spec: SpecId, count: usize, do_indent: bool) {
    let tree = p.source.tree;
    match spec.kind() {
        Spec::Import(id) => import_spec(p, tree.get(id), None),
        Spec::Value(id) => lone_value_spec(p, tree.get(id), do_indent),
        Spec::Type(id) => type_spec(p, tree.get(id), count == 1),
    }
}

/// The specs of a group in parentheses, one on a line. `print` prints
/// the spec at an index, and `pos` gives where it starts.
fn spec_lines<P, S>(p: &mut Printer<'_>, count: usize, pos: P, mut print: S)
where
    P: Fn(usize) -> Pos,
    S: FnMut(&mut Printer<'_>, usize),
{
    let mut mark = LineMark::default();
    for at in 0..count {
        if at > 0 {
            let line = p.line_for(pos(at));
            let new_section = p.lines_from(&mut mark) > 0;
            linebreak(p, line, 1, Space::Ignore, new_section);
        }
        p.record_line(&mut mark);
        print(p, at);
    }
}

/// The specs of an import block as sorting the imports left them.
fn sorted_specs(p: &mut Printer<'_>, slots: &[Slot]) {
    let tree = p.source.tree;
    let slot = |at: usize| slots.get(at).copied();
    let pos = |at: usize| {
        slot(at).map_or(Pos::NONE, |slot| {
            slot.place
                .map_or_else(|| tree.pos(slot.spec), |place| place.start)
        })
    };
    spec_lines(p, slots.len(), pos, |p, at| {
        if let Some((Spec::Import(id), place)) = slot(at).map(|slot| (slot.spec.kind(), slot.place))
        {
            import_spec(p, tree.get(id), place);
        }
    });
}

/// The specs of a group in parentheses as they are in the tree.
fn group_specs(p: &mut Printer<'_>, d: GenDecl) {
    let tree = p.source.tree;
    let specs = tree.list(d.specs);
    // Two or more `const` or `var` specs line up in cells.
    let cells = specs.len() > 1 && matches!(d.tok, Token::Const | Token::Var);
    let keep_type = if cells {
        keep_type_column(tree, specs)
    } else {
        Vec::new()
    };
    let pos = |at: usize| specs.get(at).map_or(Pos::NONE, |&s| tree.pos(s));
    spec_lines(p, specs.len(), pos, |p, at| {
        let Some(&s) = specs.get(at) else {
            return;
        };
        if cells {
            value_spec(p, value_of(tree, s), keep_type.get(at) == Some(&true));
        } else {
            spec(p, s, specs.len(), false);
        }
    });
}

/// Go's `genDecl`.
fn gen_decl(p: &mut Printer<'_>, d: GenDecl) {
    let tree = p.source.tree;
    let specs = tree.list(d.specs);
    set_comment(p, d.doc);
    set_pos(p, d.tok_pos);
    token(p, d.tok);
    space(p, Space::Blank);
    if let ([only], false) = (specs, d.lparen.is_valid()) {
        spec(p, *only, 1, true);
        return;
    }
    // A group in parentheses.
    set_pos(p, d.lparen);
    token(p, Token::Lparen);
    if !specs.is_empty() {
        space(p, Space::Indent);
        space(p, Space::Formfeed);
        let sorted = p.sorted.filter(|_| d.tok == Token::Import);
        if let Some(slots) = sorted.and_then(|sorted| sorted.block(d.lparen)) {
            sorted_specs(p, slots);
        } else {
            group_specs(p, d);
        }
        space(p, Space::Unindent);
        space(p, Space::Formfeed);
    }
    set_pos(p, d.rparen);
    token(p, Token::Rparen);
}

/// Go's `funcDecl`.
fn func_decl(p: &mut Printer<'_>, id: DeclId, d: FuncDecl) {
    let tree = p.source.tree;
    let pos = tree.pos(id);
    set_comment(p, d.doc);
    set_pos(p, pos);
    token(p, Token::Func);
    space(p, Space::Blank);
    // The column where `func` starts is known only now: the white space
    // before it goes out with it, and may put it on another line. The
    // blank after it is counted, and not written yet.
    let start = p.out.column - 5;
    if let Some(recv) = d.recv {
        parameters(p, tree.get(recv), ParamMode::Func);
        space(p, Space::Blank);
    }
    expr(p, d.name.into());
    signature(p, tree.get(d.ty));
    let header = distance_from(p, pos, start);
    func_body(p, header, Space::Vtab, d.body.map(|body| tree.get(body)));
}

/// Go's `decl`.
pub fn decl(p: &mut Printer<'_>, d: DeclId) {
    let tree = p.source.tree;
    match d.kind() {
        Decl::Bad(_) => {
            set_pos(p, tree.pos(d));
            text(p, "BadDecl");
        }
        Decl::Gen(id) => gen_decl(p, tree.get(id)),
        Decl::Func(id) => func_decl(p, d, tree.get(id)),
    }
}

/// Go's `decl` for a copy of `d` whose `Doc` is nil.
pub fn undocumented(p: &mut Printer<'_>, d: DeclId) {
    let tree = p.source.tree;
    match d.kind() {
        Decl::Bad(_) => decl(p, d),
        Decl::Gen(id) => gen_decl(
            p,
            GenDecl {
                doc: None,
                ..tree.get(id)
            },
        ),
        Decl::Func(id) => func_decl(
            p,
            d,
            FuncDecl {
                doc: None,
                ..tree.get(id)
            },
        ),
    }
}

/// Go's `spec` for a copy of the type spec `s` whose `Doc` and
/// `Comment` are nil, alone in its declaration.
pub fn uncommented(p: &mut Printer<'_>, s: Id<TypeSpec>) {
    let spec = p.source.tree.get(s);
    type_spec(
        p,
        TypeSpec {
            doc: None,
            comment: None,
            ..spec
        },
        true,
    );
}

/// Go's `numLines`: how many lines of the source `d` is on. The parser
/// gives every declaration a start and an end.
fn num_lines(p: &Printer<'_>, d: DeclId) -> usize {
    let tree = p.source.tree;
    (p.line_for(tree.end(d)) + 1).saturating_sub(p.line_for(tree.pos(d)))
}

/// Go's `declList`.
pub fn decl_list(p: &mut Printer<'_>, list: &[DeclId]) {
    let tree = p.source.tree;
    let mut tok = Token::Illegal;
    for &d in list {
        let prev = tok;
        let has_doc;
        (tok, has_doc) = match d.kind() {
            Decl::Bad(_) => (Token::Illegal, false),
            Decl::Gen(id) => (tree.get(id).tok, tree.get(id).doc.is_some()),
            Decl::Func(id) => (Token::Func, tree.get(id).doc.is_some()),
        };
        // No line break starts the output of a part of a program.
        if !p.output.is_empty() {
            // A blank line goes where the keyword changes, as from
            // `const` to `type`, and before a declaration with a doc
            // comment. A function of several lines starts a new section.
            let min = if prev != tok || has_doc { 2 } else { 1 };
            let new_section = tok == Token::Func && num_lines(p, d) > 1;
            let line = p.line_for(tree.pos(d));
            linebreak(p, line, min, Space::Ignore, new_section);
        }
        decl(p, d);
    }
}

/// Go's `file`.
pub fn file(p: &mut Printer<'_>) {
    let tree = p.source.tree;
    let file = tree.file();
    set_comment(p, file.doc);
    set_pos(p, file.package_pos);
    token(p, Token::Package);
    space(p, Space::Blank);
    if let Some(name) = file.name {
        expr(p, name.into());
    }
    decl_list(p, tree.list(file.decls));
    space(p, Space::Newline);
}
