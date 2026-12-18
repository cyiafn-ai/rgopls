//! Postfix snippets: where gopls's `addPostfixSnippetCandidates`
//! would offer one, which is not built, so the completion is refused.

use gosyntax::ast::{Expr, ExprId, Node, Stmt};
use gotypes::{Type, TypeId, under};

use super::format::type_text;
use super::{Completer, Switches};

/// gopls offers postfix snippets.
const POSTFIX: &str = "rgopls: postfix completion is not built yet";

/// The labels of gopls's postfix snippets.
const POSTFIX_LABELS: [&str; 22] = [
    "sort", "last", "reverse", "range", "for", "forr", "append", "copy", "clear", "keys", "var",
    "print", "split", "join", "ifnotnil", "len", "iferr", "variferr", "tostring", "tobytes",
    "range", "for",
];

/// Notes that gopls offers postfix snippets after the selector whose
/// operand `x` has the type `typ`, as its `addPostfixSnippetCandidates`
/// does where the editor takes snippets, a template may apply and a
/// label matches.
pub(super) fn postfix(c: &mut Completer<'_>, x: ExprId, typ: TypeId) {
    if !c.opts.has(Switches::POSTFIX.and(Switches::SNIPPETS)) || !may_postfix(c, x, typ) {
        return;
    }
    if POSTFIX_LABELS
        .iter()
        .any(|label| c.matcher.score(label) > 0.0)
    {
        c.refuse(POSTFIX);
    }
}

/// Whether a postfix template of gopls may apply to the operand `x` of
/// type `typ`: any where the selector is a statement, else only those
/// of slices, maps, arrays, channels, strings and byte slices.
fn may_postfix(c: &Completer<'_>, x: ExprId, typ: TypeId) -> bool {
    let store = c.store;
    if let Type::Tuple(_) = store.types.get(typ)
        && store.types.vars(Some(typ)).is_empty()
    {
        return false;
    }
    if statement_ok(c, x) {
        return true;
    }
    let sized = under(store, typ).is_some_and(|u| {
        matches!(
            store.types.get(u),
            Type::Slice(_) | Type::Map(_) | Type::Array(_) | Type::Chan(_)
        )
    });
    sized || matches!(type_text(c, Some(typ)).as_str(), "string" | "[]byte")
}

/// Whether the selector of the operand `x` is a statement of its own:
/// gopls's `stmtOK`, also for a selector that an assignment on a later
/// line seems to continue.
fn statement_ok(c: &Completer<'_>, x: ExprId) -> bool {
    let tree = c.tree();
    let selects = |node: &Node| matches!(node, Node::Expr(e) if matches!(e.kind(), Expr::Selector(sel) if tree.get(sel).x == x));
    let Some(at) = c.path.iter().position(selects) else {
        return false;
    };
    let Some(Node::Stmt(parent)) = c.path.get(at + 1) else {
        return false;
    };
    if let Stmt::Assign(assign) = parent.kind() {
        return c.file.line(c.pos) < c.file.line(tree.get(assign).tok_pos);
    }
    matches!(parent.kind(), Stmt::Expr(_))
}
