//! When the producers of extractions apply: gopls's
//! `canExtractFunction`, `canExtractVariable` and
//! `selectedToplevelDecls`.

use gocheck::Mode;
use gosyntax::ast::{CommentGroup, Decl, Expr, ExprId, Node, Pos, Spec, Stmt, Tree};
use gosyntax::token::Token;

use super::super::enclosing::description;
use super::{Action, Argument, Ask, Command, How, Typed, fix, func_decl, same};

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
type Extractable = (ExprId, Vec<Node>, bool);

/// Whether `x` is on the left of the assignment or among the names of
/// the value spec `parent` is.
fn assigned(tree: &Tree, parent: Option<&Node>, x: ExprId) -> bool {
    if let Some(&Node::Stmt(stmt)) = parent
        && let Stmt::Assign(assign) = stmt.kind()
    {
        return tree.list(tree.get(assign).lhs).contains(&x);
    }
    if let Some(&Node::Spec(spec)) = parent
        && let Spec::Value(spec) = spec.kind()
        && let Expr::Ident(name) = x.kind()
    {
        return tree.list(tree.get(spec).names).contains(&name);
    }
    false
}

/// The expression the selection is, if gopls can extract it:
/// `canExtractVariable` for the one expression.
fn extractable(ask: &Ask<'_>, typed: Typed<'_>) -> Option<Extractable> {
    let (start, end) = ask.span;
    if start == end {
        return None;
    }
    let (first, last) = ask.select().1?;
    let Node::Expr(x) = first else {
        return None;
    };
    if first != last {
        return None;
    }
    let ancestors = ask.ancestors(first);
    let import =
        |node: &Node| matches!(node, Node::Spec(spec) if matches!(spec.kind(), Spec::Import(_)));
    if ancestors.iter().any(import) {
        return None;
    }
    let found = typed.info.type_of(x)?;
    let value = matches!(
        found.mode,
        Mode::Constant | Mode::Variable | Mode::Value | Mode::CommaErr
    );
    if !value {
        return None;
    }
    let parent = ancestors
        .len()
        .checked_sub(2)
        .and_then(|at| ancestors.get(at));
    if assigned(ask.file.tree(), parent, x) {
        return None;
    }
    Some((x, ancestors, found.value.is_some()))
}

/// "Extract variable" or "Extract constant", for a selection of one
/// expression with a value, as `kind` asks.
pub(super) fn variable(ask: &Ask<'_>, typed: Typed<'_>, kind: &'static str) -> Vec<Action> {
    let Some((_, _, constant)) = extractable(ask, typed) else {
        return Vec::new();
    };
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
    let Some((x, ancestors, _)) = extractable(ask, typed) else {
        return Vec::new();
    };
    let (tree, src) = (ask.file.tree(), ask.file.src());
    let decl = ancestors.iter().rev().find_map(|&node| func_decl(node));
    let Some(body) = decl.and_then(|decl| tree.get(decl).body) else {
        return Vec::new();
    };
    let found = same::occurrences(tree, src, typed.info, (x, body));
    let Some(&first) = found.first() else {
        return Vec::new();
    };
    let lhs = found.iter().any(|&one| {
        let ancestors = ask.ancestors(Node::Expr(one));
        let parent = ancestors
            .len()
            .checked_sub(2)
            .and_then(|at| ancestors.get(at));
        assigned(tree, parent, one)
    });
    if found.len() <= 1 || lhs {
        return Vec::new();
    }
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
