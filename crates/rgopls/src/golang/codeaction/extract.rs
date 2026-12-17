//! When the producers of extractions apply: gopls's
//! `canExtractFunction`, `canExtractVariable` and
//! `selectedToplevelDecls`.

use gocheck::{FileInfo, Mode};
use gosyntax::ast::{CommentGroup, Decl, Expr, ExprId, Node, Pos, Spec, Stmt, Tree, go_name};
use gosyntax::token::Token;

use super::super::File;
use super::super::enclosing::description;
use super::super::find::select;
use super::{Action, Argument, Ask, Command, How, Typed, ancestors, fix, func_decl, same};

/// "Extract function" or "Extract method", for a selection of
/// statements in a function declaration: gopls's `canExtractFunction`.
pub(super) fn function(ask: &Ask<'_>, kind: &'static str) -> Vec<Action> {
    let (start, end) = ask.span;
    if start == end {
        return Vec::new();
    }
    let tree = ask.file.tree();
    let (path, ends) = ask.select();
    let (Some(&Node::Stmt(_)), Some((first, last))) = (path.last(), ends) else {
        return Vec::new();
    };
    let Some(decl) = path.iter().rev().find_map(|&node| func_decl(node)) else {
        return Vec::new();
    };
    if first == last
        && let Node::Stmt(stmt) = first
        && let Stmt::Block(block) = stmt.kind()
        && tree.get(block).list.is_empty()
    {
        return Vec::new();
    }
    if kind == "refactor.extract.method" {
        if tree.get(decl).recv.is_none() {
            return Vec::new();
        }
        return vec![fix(kind, "Extract method", "extract_method")];
    }
    vec![fix(kind, "Extract function", "extract_function")]
}

/// An expression, the nodes from the file down to it, and whether it
/// is a constant.
pub(super) type Extractable = (ExprId, Vec<Node>, bool);

/// gopls's words for an expression it does not extract.
pub(super) type Refused = String;

/// Where `x` is on the left, if it is: `an AssignStmt` where it is on
/// the left of the assignment that the last but one of `ancestors` is,
/// `a ValueSpec` where it is among the names of such a value spec.
fn assigned(tree: &Tree, ancestors: &[Node], x: ExprId) -> Option<&'static str> {
    let parent = ancestors
        .len()
        .checked_sub(2)
        .and_then(|at| ancestors.get(at));
    if let Some(&Node::Stmt(stmt)) = parent
        && let Stmt::Assign(assign) = stmt.kind()
    {
        return tree
            .list(tree.get(assign).lhs)
            .contains(&x)
            .then_some("an AssignStmt");
    }
    if let Some(&Node::Spec(spec)) = parent
        && let Spec::Value(spec) = spec.kind()
        && let Expr::Ident(name) = x.kind()
    {
        return tree
            .list(tree.get(spec).names)
            .contains(&name)
            .then_some("a ValueSpec");
    }
    None
}

/// gopls's words for the expression `x`, of the type `go/ast` names,
/// with what `rest` says of it.
fn node_words(tree: &Tree, x: ExprId, rest: &str) -> Refused {
    format!("node *ast.{} {rest}", go_name(tree, Node::Expr(x)))
}

/// The expression the selection `span` of `file` is, if gopls can
/// extract it: `canExtractVariable` for the one expression.
///
/// # Errors
///
/// gopls's words for why it cannot.
pub(super) fn extractable(
    file: &File,
    span: (Pos, Pos),
    info: &FileInfo,
) -> Result<Extractable, Refused> {
    let (start, end) = span;
    if start == end {
        return Err("empty selection".to_owned());
    }
    let tree = file.tree();
    let (first, last) = select(tree, file.src().len(), start, end)
        .1
        .ok_or_else(|| "invalid selection".to_owned())?;
    let (Node::Expr(x), true) = (first, first == last) else {
        return Err("selection is not an expression".to_owned());
    };
    let ancestors = ancestors(file, first);
    let import =
        |node: &Node| matches!(node, Node::Spec(spec) if matches!(spec.kind(), Spec::Import(_)));
    if ancestors.iter().any(import) {
        return Err("cannot extract variable or constant in an import block".to_owned());
    }
    let found = info.type_of(x);
    let value = found.is_some_and(|found| {
        matches!(
            found.mode,
            Mode::Constant | Mode::Variable | Mode::Value | Mode::CommaErr
        )
    });
    if !value {
        return Err("selection is not a single-valued expression".to_owned());
    }
    let constant = found.is_some_and(|found| found.value.is_some());
    Ok((x, ancestors, constant))
}

/// The refusal of `x`, which `ancestors` leads to, where it is on the
/// left of an assignment or a value spec.
pub(super) fn on_left(file: &File, x: ExprId, ancestors: &[Node]) -> Result<(), Refused> {
    let tree = file.tree();
    let refused = |what| Err(node_words(tree, x, &format!("is in LHS of {what}")));
    assigned(tree, ancestors, x).map_or(Ok(()), refused)
}

/// The expressions of the body of the function declaration around
/// `x` that are the same as `x`, which `ancestors` leads to, if gopls
/// can extract them all: `canExtractVariable` for every occurrence.
///
/// # Errors
///
/// gopls's words for why it cannot.
pub(super) fn occurrences(
    file: &File,
    info: &FileInfo,
    (x, ancestors): (ExprId, &[Node]),
) -> Result<Vec<ExprId>, Refused> {
    let (tree, src) = (file.tree(), file.src());
    let decl = ancestors.iter().rev().find_map(|&node| func_decl(node));
    let Some(body) = decl.and_then(|decl| tree.get(decl).body) else {
        return Err(node_words(tree, x, "is not inside a function"));
    };
    let found = same::occurrences(tree, src, info, (x, body));
    for &one in &found {
        on_left(file, one, &super::ancestors(file, Node::Expr(one)))?;
    }
    Ok(found)
}

/// "Extract variable" or "Extract constant", for a selection of one
/// expression with a value, as `kind` asks.
pub(super) fn variable(ask: &Ask<'_>, typed: Typed<'_>, kind: &'static str) -> Vec<Action> {
    let Ok((x, ancestors, constant)) = extractable(ask.file, ask.span, typed.info) else {
        return Vec::new();
    };
    if on_left(ask.file, x, &ancestors).is_err() {
        return Vec::new();
    }
    if (kind == "refactor.extract.constant") != constant {
        return Vec::new();
    }
    let title = if constant {
        "Extract constant"
    } else {
        "Extract variable"
    };
    vec![fix(kind, title, "extract_variable")]
}

/// "Extract N occurrences of X", for a selection of one expression
/// with a value that a function body has more than once, as `kind`
/// asks for a constant or not: `canExtractVariable` for them all.
pub(super) fn every(ask: &Ask<'_>, typed: Typed<'_>, kind: &'static str) -> Vec<Action> {
    let Ok((x, ancestors, _)) = extractable(ask.file, ask.span, typed.info) else {
        return Vec::new();
    };
    let found = occurrences(ask.file, typed.info, (x, &ancestors)).unwrap_or_default();
    let Some(&first) = found.first() else {
        return Vec::new();
    };
    if found.len() <= 1 {
        return Vec::new();
    }
    let (tree, src) = (ask.file.tree(), ask.file.src());
    let constant = typed
        .info
        .type_of(first)
        .is_some_and(|found| found.value.is_some());
    if (kind == "refactor.extract.constant-all") != constant {
        return Vec::new();
    }
    let text = src.get(tree.pos(first).offset()..tree.end(first).offset());
    let text = String::from_utf8_lossy(text.unwrap_or_default());
    let desc = if text.len() >= 40 || text.contains('\n') {
        description(tree, first)
    } else {
        text.into_owned()
    };
    let count = found.len();
    let title = if constant {
        format!("Extract {count} occurrences of const expression: {desc}")
    } else {
        format!("Extract {count} occurrences of {desc}")
    };
    vec![fix(kind, &title, "extract_variable_all")]
}

/// Whether `[a, b)` and `[c, d)` share a position.
fn intersects(a: Pos, b: Pos, c: Pos, d: Pos) -> bool {
    c < b && a < d
}

/// Whether `[a, b)` holds `[c, d)`.
fn contains(a: Pos, b: Pos, c: Pos, d: Pos) -> bool {
    a <= c && d <= b
}

/// The length of the keyword a declaration of `tok` starts with, for
/// the keywords a selection of which selects the declaration.
fn keyword(tok: Token) -> u32 {
    if tok == Token::Type {
        4
    } else if tok == Token::Const {
        5
    } else if tok == Token::Var {
        3
    } else {
        0
    }
}

/// Whether the selection holds whole declarations of the file, and no
/// part of a comment: gopls's `selectedToplevelDecls`.
fn whole_decls(ask: &Ask<'_>) -> bool {
    let tree = ask.file.tree();
    let file = tree.file();
    let (mut start, mut end) = ask.span;
    let clause_end = file.name.map_or(file.package_pos, |name| tree.end(name));
    if intersects(start, end, file.package_pos, clause_end) {
        return false;
    }
    let mut named = false;
    for &decl in tree.list(file.decls) {
        let (pos, decl_end) = (tree.pos(decl), tree.end(decl));
        if !intersects(start, end, pos, decl_end) {
            continue;
        }
        let (doc, name) = match decl.kind() {
            Decl::Bad(_) => return false,
            Decl::Func(func) => {
                let func = tree.get(func);
                if contains(pos, tree.end(func.name), start, end) {
                    (start, end) = (pos, decl_end);
                }
                (func.doc, true)
            }
            Decl::Gen(general) => {
                let general = tree.get(general);
                if general.tok == Token::Import {
                    return false;
                }
                let word = keyword(general.tok);
                if word > 0 && contains(pos, pos.plus(word), start, end) {
                    (start, end) = (pos, decl_end);
                }
                let first = tree.list(general.specs).first();
                (
                    general.doc,
                    first.is_some_and(|spec| !matches!(spec.kind(), Spec::Import(_))),
                )
            }
        };
        if !contains(start, end, pos, decl_end) {
            return false;
        }
        named = named || name;
        if let Some(doc) = doc
            && tree.pos(doc) < start
        {
            start = tree.pos(doc);
        }
    }
    let groups = tree.ids::<CommentGroup>();
    let cut = groups
        .map(|group| (tree.pos(group), tree.end(group)))
        .any(|(pos, group_end)| {
            intersects(start, end, pos, group_end) && !contains(start, end, pos, group_end)
        });
    named && !cut
}

/// "Extract declarations to new file", for a selection of whole
/// declarations of the file.
pub(super) fn to_new_file(ask: &Ask<'_>) -> Vec<Action> {
    if !whole_decls(ask) {
        return Vec::new();
    }
    let title = "Extract declarations to new file";
    let command = Command {
        title: title.to_owned(),
        name: "gopls.extract_to_new_file",
        arguments: vec![Argument::Location],
    };
    vec![Action {
        title: title.to_owned(),
        kind: "refactor.extract.toNewFile",
        how: How::Command(command),
    }]
}
