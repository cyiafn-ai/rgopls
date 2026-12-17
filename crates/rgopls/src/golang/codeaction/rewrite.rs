//! The producers of rewrites that read the syntax alone: gopls's
//! `refactorRewriteChangeQuote`, `refactorRewriteInvertIf`,
//! `refactorRewriteEliminateDotImport` and the two of struct tags.

use gosyntax::ast::{Expr, Id, ImportSpec, Node, Pos, Stmt, StructType, Tree};
use gosyntax::literal::{can_backquote, quote_bytes, unquote_bytes};
use gosyntax::token::Token;

use super::super::enclosing;
use super::super::find::inspect;
use super::{Action, Argument, Ask, Command, How, Unbuilt, fix};

/// "Convert to raw string literal" or "Convert to interpreted string
/// literal", for a selection in a string literal: gopls's
/// `convertStringLiteral`.
pub(super) fn change_quote(ask: &Ask<'_>) -> Vec<Action> {
    let (file, (start, end)) = (ask.file, ask.span);
    let path = enclosing::path(file.tree(), file.src(), start, end).nodes;
    let Some(&Node::Expr(x)) = path.first() else {
        return Vec::new();
    };
    let Expr::BasicLit(lit) = x.kind() else {
        return Vec::new();
    };
    let lit = file.tree().get(lit);
    if lit.kind != Token::String {
        return Vec::new();
    }
    let value = lit.value(file.src());
    let Ok(text) = unquote_bytes(&value) else {
        return Vec::new();
    };
    let interpreted = value.first() == Some(&b'"');
    let (title, new) = if interpreted {
        let lines: Vec<u8> = text.iter().copied().filter(|&byte| byte != b'\n').collect();
        if !can_backquote(&lines) {
            return Vec::new();
        }
        let raw = format!("`{}`", String::from_utf8_lossy(&text));
        ("Convert to raw string literal", raw)
    } else {
        ("Convert to interpreted string literal", quote_bytes(&text))
    };
    let Some(range) = file.range(lit.pos, lit.end) else {
        return Vec::new();
    };
    vec![Action {
        title: title.to_owned(),
        kind: "refactor.rewrite.changeQuote",
        how: How::Edit(vec![(range, new)]),
    }]
}

/// "Invert 'if' condition", for a selection in an `if` statement with
/// an `else` block: gopls's `canInvertIfCondition`.
pub(super) fn invert_if(ask: &Ask<'_>) -> Vec<Action> {
    let tree = ask.file.tree();
    let path = ask.path();
    let found = path.iter().rev().find_map(|&node| {
        let Node::Stmt(stmt) = node else {
            return None;
        };
        let Stmt::If(stmt) = stmt.kind() else {
            return None;
        };
        Some(tree.get(stmt))
    });
    let Some(els) = found.and_then(|stmt| stmt.els) else {
        return Vec::new();
    };
    if matches!(els.kind(), Stmt::If(_)) {
        return Vec::new();
    }
    vec![fix(
        "refactor.rewrite.invertIf",
        "Invert 'if' condition",
        "invert_if_condition",
    )]
}

/// Where an import spec starts: at its name, if it has one.
fn import_pos(tree: &Tree, spec: &ImportSpec) -> Pos {
    spec.name
        .map_or_else(|| tree.get(spec.path).pos, |name| tree.get(name).pos)
}

/// Nothing, for a selection that is not in a dot import.
///
/// # Errors
///
/// [`Unbuilt`] for one that is.
pub(super) fn dot_import(ask: &Ask<'_>) -> Result<Vec<Action>, Unbuilt> {
    let (start, end) = ask.span;
    let (tree, src) = (ask.file.tree(), ask.file.src());
    let holds =
        |spec: &&ImportSpec| import_pos(tree, spec) <= start && end <= tree.get(spec.path).end;
    let spec = tree.all::<ImportSpec>().iter().find(holds);
    let dotted = spec
        .and_then(|spec| spec.name)
        .is_some_and(|name| tree.get(name).name(src) == b".");
    if dotted {
        return Err(Unbuilt("dot imports"));
    }
    Ok(Vec::new())
}

/// Whether a field of `node` touches the selection, and has a tag if
/// `tagged`: gopls's `selectionContainsStructField`.
fn touches_field(ask: &Ask<'_>, node: Id<StructType>, tagged: bool) -> bool {
    let (start, end) = ask.span;
    let tree = ask.file.tree();
    let fields = tree.get(tree.get(node).fields).list;
    (0..fields.len()).map(|at| fields.id(at)).any(|field| {
        let node = Node::Field(field);
        start <= tree.end(node)
            && end >= tree.pos(node)
            && (!tagged || tree.get(field).tag.is_some())
    })
}

/// The struct type `node` is, if it is one.
const fn struct_type(node: Node) -> Option<Id<StructType>> {
    let Node::Expr(x) = node else {
        return None;
    };
    let Expr::StructType(id) = x.kind() else {
        return None;
    };
    Some(id)
}

/// Whether the selection is in a struct type or holds one with a field
/// it touches: gopls's `selectionContainsStruct`.
fn holds_struct(ask: &Ask<'_>, tagged: bool) -> bool {
    let tree = ask.file.tree();
    let path = ask.path();
    let Some(&cursor) = path.last() else {
        return false;
    };
    if struct_type(cursor).is_some() {
        return true;
    }
    let around = path.iter().rev().filter_map(|&node| struct_type(node));
    if around
        .into_iter()
        .any(|node| touches_field(ask, node, tagged))
    {
        return true;
    }
    let mut found = false;
    inspect(tree, cursor, |node| {
        found = found || struct_type(node).is_some_and(|node| touches_field(ask, node, tagged));
        !found
    });
    found
}

/// "Add struct tags" or "Remove struct tags", for a selection that a
/// struct holds or that holds one, when the editor asks no questions.
///
/// # Errors
///
/// [`Unbuilt`] for an editor that asks questions.
pub(super) fn tags(ask: &Ask<'_>, kind: &'static str) -> Result<Vec<Action>, Unbuilt> {
    let add = kind == "refactor.rewrite.addTags";
    if !holds_struct(ask, !add) {
        return Ok(Vec::new());
    }
    if ask.session.dialogs {
        return Err(Unbuilt("dialogs with the user"));
    }
    let title = if add {
        "Add struct tags"
    } else {
        "Remove struct tags"
    };
    let command = Command {
        title: title.to_owned(),
        name: "gopls.modify_tags",
        arguments: vec![Argument::Tags { add }],
    };
    Ok(vec![Action {
        title: title.to_owned(),
        kind,
        how: How::Command(command),
    }])
}
