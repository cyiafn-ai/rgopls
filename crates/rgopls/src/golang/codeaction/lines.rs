//! Split and joined lines: when their producers apply, gopls's
//! `findSplitJoinTarget`, `canSplitLines` and `canJoinLines`, and
//! their fixes, `splitLines`, `joinLines` and `processLines`.

use gosyntax::ast::{CommentGroup, Expr, ExprId, FuncType, Id, Node, Pos};

use super::super::File;
use super::super::find::innermost;
use super::fixes::{Edit, Fixed};
use super::{Action, Ask, fix};

/// Where a node starts and ends.
type Extent = (Pos, Pos);

/// A list gopls splits or joins: what its items are called, their
/// extents, its brackets, the extents of the comments between them,
/// and whether its last item is spread with `...`.
struct Found {
    /// What the items are called in a title.
    what: &'static str,
    /// Where each item starts and ends.
    items: Vec<Extent>,
    /// The opening and the closing bracket.
    brackets: Extent,
    /// The comment groups between the brackets.
    comments: Vec<Extent>,
    /// Whether the list is the arguments of a call with `...`.
    spread: bool,
}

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
    /// Whether the list is the arguments of a call with `...`.
    spread: bool,
}

/// The items of `list`, unless one is a bad expression.
fn exprs(file: &File, list: &[ExprId]) -> Option<Vec<Extent>> {
    let tree = file.tree();
    let bad = list.iter().any(|x| matches!(x.kind(), Expr::Bad(_)));
    (!bad).then(|| list.iter().map(|&x| (tree.pos(x), tree.end(x))).collect())
}

/// The parameters or the results of `func`, if `child` is one of them.
fn fields(file: &File, func: Id<FuncType>, child: Node) -> Option<Target> {
    let tree = file.tree();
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
        spread: false,
    })
}

/// The list that the edge from `parent` to `child` is an item of, or
/// the list `child` is: the first of the path up from the selection.
fn target_at(file: &File, parent: Node, child: Node) -> Option<Target> {
    let tree = file.tree();
    let Node::Expr(parent) = parent else {
        return None;
    };
    if let Expr::FuncType(func) = parent.kind() {
        return fields(file, func, child);
    }
    let Node::Expr(item) = child else {
        return None;
    };
    if let Expr::Call(call) = parent.kind() {
        let call = tree.get(call);
        let args = tree.list(call.args);
        return args.contains(&item).then(|| Target {
            what: "arguments",
            items: exprs(file, args),
            brackets: (call.lparen, call.rparen),
            shape: (b'(', b')'),
            spread: call.ellipsis.is_valid(),
        });
    }
    let Expr::CompositeLit(lit) = parent.kind() else {
        return None;
    };
    let lit = tree.get(lit);
    let elts = tree.list(lit.elts);
    elts.contains(&item).then(|| Target {
        what: "elements",
        items: exprs(file, elts),
        brackets: (lit.lbrace, lit.rbrace),
        shape: (b'{', b'}'),
        spread: false,
    })
}

/// The list gopls would split or join for the selection `span` of
/// `file`, with the comments in its brackets, if it can:
/// `findSplitJoinTarget` and `canSplitJoinLines`.
fn target(file: &File, (start, end): Extent) -> Option<Found> {
    let tree = file.tree();
    let src = file.src();
    let path = innermost(tree, src.len(), start, end);
    let mut pairs = path.windows(2).rev();
    let target = pairs.find_map(|pair| {
        let &[parent, child] = pair else {
            return None;
        };
        target_at(file, parent, child)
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
    let at = |pos: Pos| src.get(pos.offset()).copied();
    if at(open) != Some(target.shape.0) || at(close) != Some(target.shape.1) {
        return None;
    }
    if items.len() <= 1 {
        return None;
    }
    let groups = tree.ids::<CommentGroup>();
    let comments: Vec<Extent> = groups
        .map(|group| (tree.pos(group), tree.end(group)))
        .filter(|&(pos, end)| open <= pos && end <= close)
        .collect();
    let line = comments.iter().any(|&(pos, _)| {
        !src.get(pos.offset()..)
            .is_some_and(|text| text.starts_with(b"/*"))
    });
    (!line).then_some(Found {
        what: target.what,
        items,
        brackets: target.brackets,
        comments,
        spread: target.spread,
    })
}

/// "Split ITEMS into separate lines" or "Join ITEMS into one line", as
/// `kind` asks, for a selection in a list whose items share a line or
/// lie on more than one.
pub(super) fn lines(ask: &Ask<'_>, kind: &'static str) -> Vec<Action> {
    let Some(Found { what, items, .. }) = target(ask.file, ask.span) else {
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

/// The white space that starts the line of `pos` in `file`.
pub(super) fn indent_of(file: &File, pos: Pos) -> String {
    let src = file.src();
    let start = file.line_start(file.line(pos)).map_or(0, Pos::offset);
    let line = src.get(start..).unwrap_or_default();
    let line = line.split(|&byte| byte == b'\n').next().unwrap_or_default();
    let line = String::from_utf8_lossy(line);
    let trimmed = line.trim_start_matches(char::is_whitespace);
    line.get(..line.len() - trimmed.len())
        .unwrap_or_default()
        .to_owned()
}

/// The edits that put each item of the list at the selection `span`
/// of `file` on a line of its own, or all of them on one line, as
/// `split` says: gopls's `splitLines` and `joinLines`.
pub(super) fn relined(file: &File, span: Extent, split: bool) -> Fixed {
    let Some(found) = target(file, span) else {
        return Fixed::Edits(Vec::new());
    };
    let (open, close) = found.brackets;
    let indent = indent_of(file, open);
    let (sep, prefix, suffix, indent) = if split {
        (",\n", "\n", format!(",\n{indent}"), format!("{indent}\t"))
    } else {
        (", ", "", String::new(), String::new())
    };
    let last = found.items.last().copied();
    let mut nodes: Vec<(Extent, bool)> = found
        .items
        .iter()
        .map(|&item| (item, found.spread && Some(item) == last))
        .chain(found.comments.iter().map(|&group| (group, false)))
        .collect();
    nodes.sort_by_key(|&((pos, _), _)| pos);
    let (Some(&((first, _), _)), Some(&((_, end), _))) = (nodes.first(), nodes.last()) else {
        return Fixed::Edits(Vec::new());
    };
    let edit = |start: Pos, end: Pos, new: String| Edit { start, end, new };
    let mut edits = vec![
        edit(open.plus(1), first, format!("{prefix}{indent}")),
        edit(end, close, suffix),
    ];
    let src = file.src();
    for pair in nodes.windows(2) {
        let &[((_, pos), _), ((next, next_end), spread)] = pair else {
            continue;
        };
        if pos > next {
            continue;
        }
        let between = src.get(pos.offset()..next.offset()).unwrap_or_default();
        if !between.contains(&b',') {
            continue;
        }
        edits.push(edit(pos, next, format!("{sep}{indent}")));
        if spread {
            edits.push(edit(next_end, next_end, "...".to_owned()));
        }
    }
    Fixed::Edits(edits)
}
