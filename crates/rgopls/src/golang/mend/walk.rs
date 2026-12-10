//! The two walks of gopls's `parsego.Parse` over a tree: `fixAST`, which
//! changes the tree as it goes, and `fixSrc`, which stops at the first
//! addition to the text.

use gosyntax::ast::{Expr, Node, Stmt, Tree, children};
use gosyntax::parser::Parsed;

use super::nodes::{self, Mending};
use super::text::Text;
use super::{Fix, added};

/// A node whose children a walk goes through.
struct Frame {
    node: Node,
    children: Vec<Node>,
    next: usize,
    /// The count of changes when `children` was read.
    seen: usize,
}

/// What a visit tells the walk.
enum Visit {
    /// Go on into the children.
    Descend,
    /// Leave the children out.
    Skip,
    /// Leave the children out, and walk the tree from this node now.
    Again(Node),
}

/// The walks of `fixAST` under way: the last one goes on first. A walk
/// from the parent of a changed node runs before the walk that changed
/// it goes on, as gopls's `fixAST` calls itself there.
struct Walks<'a> {
    mending: Mending<'a>,
    stack: Vec<Vec<Frame>>,
    fixes: &'a mut Vec<Fix>,
    changes: usize,
}

/// Mends the tree of `parsed`, whose text is `src`, as gopls's `fixAST`
/// does, and adds what it did to `fixes`.
///
/// gopls walks the tree with `ast.PreorderStack`, which reads a field of
/// a node when it gets there, so a child that a change put in place of
/// another is walked. Here the children of a node are read again after a
/// change.
pub fn fix_ast(parsed: &mut Parsed, src: &[u8], fixes: &mut Vec<Fix>) {
    let Parsed { tree, lines, .. } = parsed;
    let text = Text { src, lines };
    let mut walks = Walks {
        mending: Mending { tree, text },
        stack: Vec::new(),
        fixes,
        changes: 0,
    };
    begin(&mut walks, Node::File);
    while let Some(walk) = walks.stack.last_mut() {
        let Some(frame) = walk.last_mut() else {
            walks.stack.pop();
            continue;
        };
        if frame.seen != walks.changes {
            frame.children.clear();
            children(walks.mending.tree, frame.node, &mut frame.children);
            frame.seen = walks.changes;
        }
        let Some(&child) = frame.children.get(frame.next) else {
            walk.pop();
            continue;
        };
        frame.next += 1;
        let parent = frame.node;
        step(&mut walks, child, Some(parent));
    }
}

/// Starts a walk from `root`, which has no parent in it.
fn begin(walks: &mut Walks<'_>, root: Node) {
    walks.stack.push(Vec::new());
    step(walks, root, None);
}

/// Visits `node` and goes on as the visit says.
fn step(walks: &mut Walks<'_>, node: Node, parent: Option<Node>) {
    match visit(walks, node, parent) {
        Visit::Descend => {
            let mut frame = Frame {
                node,
                children: Vec::new(),
                next: 0,
                seen: walks.changes,
            };
            children(walks.mending.tree, node, &mut frame.children);
            if let Some(walk) = walks.stack.last_mut() {
                walk.push(frame);
            }
        }
        Visit::Skip => {}
        Visit::Again(root) => begin(walks, root),
    }
}

/// gopls's visit of one node in `fixAST`.
fn visit(walks: &mut Walks<'_>, node: Node, parent: Option<Node>) -> Visit {
    let (fix, visit) = mend(&mut walks.mending, node, parent);
    if let Some(fix) = fix {
        walks.fixes.push(fix);
        walks.changes += 1;
    }
    visit
}

/// The fix gopls's `fixAST` makes at `node`, if any, and where its walk
/// goes next.
fn mend(m: &mut Mending<'_>, node: Node, parent: Option<Node>) -> (Option<Fix>, Visit) {
    let again = || parent.map_or(Visit::Skip, Visit::Again);
    if let Node::Stmt(id) = node {
        if let Stmt::Bad(bad) = id.kind() {
            if nodes::defer_or_go(m, bad, parent) {
                return (Some(Fix::DeferOrGo), again());
            }
            return (None, Visit::Skip);
        }
        if let Stmt::Block(block) = id.kind()
            && in_switch(parent)
            && nodes::empty_switch(m, block)
        {
            return (Some(Fix::EmptySwitch), Visit::Descend);
        }
    }
    if let Node::Expr(id) = node {
        if let Expr::Bad(bad) = id.kind() {
            if nodes::array_type(m, bad, parent) {
                return (Some(Fix::ArrayType), again());
            }
            let init = nodes::init_stmt(m, bad, parent).then_some(Fix::Init);
            return (init, Visit::Skip);
        }
        if let Expr::Selector(sel) = id.kind()
            && nodes::phantom_selector(m, sel)
        {
            return (Some(Fix::PhantomSelector), Visit::Descend);
        }
    }
    (None, Visit::Descend)
}

/// Whether `parent` is a statement whose body holds clauses.
const fn in_switch(parent: Option<Node>) -> bool {
    matches!(parent, Some(Node::Stmt(p)) if matches!(p.kind(), Stmt::Switch(_) | Stmt::TypeSwitch(_) | Stmt::Select(_)))
}

/// A text with an addition, and the fix that made it.
type Added = (Vec<u8>, Fix);

/// The first addition gopls's `fixSrc` makes to `src`, the text of
/// `parsed`, with its kind.
pub fn fix_src(parsed: &Parsed, src: &[u8]) -> Option<Added> {
    let tree = &parsed.tree;
    let text = Text {
        src,
        lines: &parsed.lines,
    };
    let (mut next, mut inner) = (vec![(Node::File, Node::File)], Vec::new());
    while let Some((node, parent)) = next.pop() {
        let added = addition(tree, text, node, parent);
        if added.is_some() {
            return added;
        }
        children(tree, node, &mut inner);
        while let Some(child) = inner.pop() {
            next.push((child, node));
        }
    }
    None
}

/// The addition gopls's `fixSrc` makes at `node`, if any.
fn addition(tree: &Tree, text: Text<'_>, node: Node, parent: Node) -> Option<Added> {
    if let Node::Stmt(id) = node
        && let Stmt::Block(block) = id.kind()
    {
        return added::missing_curlies(tree, text, block, parent)
            .map(|added| (added, Fix::Curlies));
    }
    if let Node::Expr(id) = node
        && let Expr::Selector(sel) = id.kind()
    {
        return added::dangling_selector(tree, text, sel)
            .map(|added| (added, Fix::DanglingSelector));
    }
    None
}
