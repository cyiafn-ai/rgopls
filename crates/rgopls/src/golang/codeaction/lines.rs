//! When the producers of split and joined lines apply: gopls's
//! `findSplitJoinTarget`, `canSplitLines` and `canJoinLines`.

use gosyntax::ast::{CommentGroup, Expr, ExprId, FuncType, Id, Node, Pos};

use super::{Action, Ask, fix};

/// Where a node starts and ends.
type Extent = (Pos, Pos);

/// What the items of a list are called, and their extents.
type Items = (&'static str, Vec<Extent>);

/// The items of a list in brackets: what they are called, their
/// extents, and the brackets.
struct Target {
    /// What the items are called in a title.
    what: &'static str,
    /// Where each item starts and ends, or nothing if one is a bad
    /// expression.
    items: Option<Vec<Extent>>,
    /// The opening and the closing bracket.
    brackets: Extent,
    /// The bytes the brackets are.
    shape: (u8, u8),
}

/// The items of `list`, unless one is a bad expression.
fn exprs(ask: &Ask<'_>, list: &[ExprId]) -> Option<Vec<Extent>> {
    let tree = ask.file.tree();
    let bad = list.iter().any(|x| matches!(x.kind(), Expr::Bad(_)));
    (!bad).then(|| list.iter().map(|&x| (tree.pos(x), tree.end(x))).collect())
}

/// The parameters or the results of `func`, if `child` is one of them.
fn fields(ask: &Ask<'_>, func: Id<FuncType>, child: Node) -> Option<Target> {
    let tree = ask.file.tree();
    let func = tree.get(func);
    let Node::FieldList(list) = child else {
        return None;
    };
    let what = if list == func.params {
        "parameters"
    } else if func.results == Some(list) {
        "results"
    } else {
        return None;
    };
    let list = tree.get(list);
    let fields = (0..list.list.len()).map(|at| list.list.id(at));
    let items = fields
        .map(|field| (tree.pos(field), tree.end(field)))
        .collect();
    Some(Target {
        what,
        items: Some(items),
        brackets: (list.opening, list.closing),
        shape: (b'(', b')'),
    })
}

/// The list that the edge from `parent` to `child` is an item of, or
/// the list `child` is: the first of the path up from the selection.
fn target_at(ask: &Ask<'_>, parent: Node, child: Node) -> Option<Target> {
    let tree = ask.file.tree();
    let Node::Expr(parent) = parent else {
        return None;
    };
    if let Expr::FuncType(func) = parent.kind() {
        return fields(ask, func, child);
    }
    let Node::Expr(item) = child else {
        return None;
    };
    if let Expr::Call(call) = parent.kind() {
        let call = tree.get(call);
        let args = tree.list(call.args);
        return args.contains(&item).then(|| Target {
            what: "arguments",
            items: exprs(ask, args),
            brackets: (call.lparen, call.rparen),
            shape: (b'(', b')'),
        });
    }
    let Expr::CompositeLit(lit) = parent.kind() else {
        return None;
    };
    let lit = tree.get(lit);
    let elts = tree.list(lit.elts);
    elts.contains(&item).then(|| Target {
        what: "elements",
        items: exprs(ask, elts),
        brackets: (lit.lbrace, lit.rbrace),
        shape: (b'{', b'}'),
    })
}

/// The list gopls would split or join for the selection, with the
/// comments in its brackets, if it can: `findSplitJoinTarget` and
/// `canSplitJoinLines`. It gives the name of the items and their
/// extents.
fn target(ask: &Ask<'_>) -> Option<Items> {
    let path = ask.path();
    let mut pairs = path.windows(2).rev();
    let target = pairs.find_map(|pair| {
        let &[parent, child] = pair else {
            return None;
        };
        target_at(ask, parent, child)
    })?;
    let items = target.items?;
    let (open, close) = target.brackets;
    if !open.is_valid() || !close.is_valid() || open >= close {
        return None;
    }
    let inside =
        |&(pos, end): &Extent| pos.is_valid() && end.is_valid() && open < pos && end <= close;
    if !items.iter().all(inside) {
        return None;
    }
    let src = ask.file.src();
    let at = |pos: Pos| src.get(pos.offset()).copied();
    if at(open) != Some(target.shape.0) || at(close) != Some(target.shape.1) {
        return None;
    }
    if items.len() <= 1 {
        return None;
    }
    let tree = ask.file.tree();
    let groups = tree.ids::<CommentGroup>();
    let line = groups
        .map(|group| (tree.pos(group), tree.end(group)))
        .filter(|&(pos, end)| open <= pos && end <= close)
        .any(|(pos, _)| {
            !src.get(pos.offset()..)
                .is_some_and(|text| text.starts_with(b"/*"))
        });
    (!line).then_some((target.what, items))
}

/// "Split ITEMS into separate lines" or "Join ITEMS into one line", as
/// `kind` asks, for a selection in a list whose items share a line or
/// lie on more than one.
pub(super) fn lines(ask: &Ask<'_>, kind: &'static str) -> Vec<Action> {
    let Some((what, items)) = target(ask) else {
        return Vec::new();
    };
    let file = ask.file;
    let split = kind == "refactor.rewrite.splitLines";
    let mut lines = items.windows(2).map(|pair| {
        let &[(_, prev), (next, _)] = pair else {
            return false;
        };
        file.line(prev) == file.line(next)
    });
    if split {
        if !lines.any(|shared| shared) {
            return Vec::new();
        }
        let title = format!("Split {what} into separate lines");
        return vec![fix(kind, &title, "split_lines")];
    }
    if !lines.any(|shared| !shared) {
        return Vec::new();
    }
    let title = format!("Join {what} into one line");
    vec![fix(kind, &title, "join_lines")]
}
