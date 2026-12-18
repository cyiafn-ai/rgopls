//! Go's `ast.CommentMap`: the node of a file each comment group
//! belongs to, and the groups of the nodes of a subtree.

use std::collections::HashSet;

use gosyntax::ast::{CommentGroup, Id, Node, Tree};

use super::File;
use super::find::inspect;

/// The node of each comment group of a file, by the group's place
/// among the groups in source order.
#[derive(Clone, Debug)]
pub struct CommentMap {
    /// The groups, in source order, each with the node it belongs to.
    pairs: Vec<Pair>,
}

/// Where a group starts and ends, as offsets, and on which lines.
#[derive(Clone, Copy)]
struct Span {
    /// Its start.
    pos: usize,
    /// Its end.
    end: usize,
    /// The line of its start.
    line: usize,
    /// The line of its end.
    end_line: usize,
}

/// Where the comment group `group` of `file` is: Go's `Pos` and `End`.
fn group_span(file: &File, group: Id<CommentGroup>) -> Span {
    let tree = file.tree();
    let list = tree.list(tree.get(group).list);
    let pos = list
        .first()
        .map_or(gosyntax::ast::Pos::NONE, |first| first.slash);
    let end = list.last().map_or(pos, |last| last.end);
    let returns = list.last().map_or(0, |last| last.carriage_returns);
    let end_offset = end
        .offset()
        .saturating_sub(usize::try_from(returns).unwrap_or(usize::MAX));
    Span {
        pos: pos.offset(),
        end: end_offset,
        line: file.line(pos),
        end_line: file.line(end),
    }
}

/// Whether `node` is what Go's comment map calls a node group: a node
/// of importance that a comment on its last line belongs to.
const fn grouping(node: Node) -> bool {
    matches!(
        node,
        Node::File | Node::Field(_) | Node::Decl(_) | Node::Spec(_) | Node::Stmt(_)
    )
}

/// Pops the nodes of `stack` that end at or before `pos`, and gives
/// the outermost of them: Go's `nodeStack.pop`.
fn pop(tree: &Tree, stack: &mut Vec<Node>, pos: usize) -> Option<Node> {
    let mut top = None;
    while let Some(&last) = stack.last() {
        if tree.end(last).offset() > pos {
            break;
        }
        top = Some(last);
        stack.pop();
    }
    top
}

/// A comment group and the node it belongs to.
type Pair = (Id<CommentGroup>, Node);

/// What Go's `NewCommentMap` keeps while it walks the nodes of a file.
struct Walk<'file> {
    /// The file.
    file: &'file File,
    /// The node groups that may still enclose the next comment.
    stack: Vec<Node>,
    /// The node before the next one, with the line of its end.
    previous: Option<(Node, usize)>,
    /// The last node group popped, with the line of its end.
    group_node: Option<(Node, usize)>,
    /// The groups placed so far.
    pairs: Vec<Pair>,
}

impl Walk<'_> {
    /// Pairs `group`, at `span`, with its node, where `q`, on the line
    /// `q_line`, is the next node, none at the end of the file.
    fn place(&mut self, group: Id<CommentGroup>, span: Span, q: Option<Node>, q_line: usize) {
        let tree = self.file.tree();
        if let Some(top) = pop(tree, &mut self.stack, span.pos) {
            self.group_node = Some((top, self.file.line(tree.end(top))));
        }
        let near = |end_line: usize, last: bool| {
            end_line == span.line
                || (end_line + 1 == span.line && span.end_line + 1 < q_line)
                || last
        };
        let assoc = match (self.group_node, self.previous) {
            (Some((node, line)), _) if near(line, false) => Some(node),
            (_, Some((node, line))) if near(line, q.is_none()) => Some(node),
            _ => q,
        };
        if let Some(assoc) = assoc {
            self.pairs.push((group, assoc));
        }
    }

    /// Steps past the node `q`.
    fn pass(&mut self, q: Node) {
        let tree = self.file.tree();
        self.previous = Some((q, self.file.line(tree.end(q))));
        if grouping(q) {
            pop(tree, &mut self.stack, tree.pos(q).offset());
            self.stack.push(q);
        }
    }
}

impl CommentMap {
    /// Go's `ast.NewCommentMap` of the file `file` with all its
    /// comments.
    #[must_use]
    pub fn new(file: &File) -> Self {
        let tree = file.tree();
        let mut groups: Vec<_> = tree
            .ids::<CommentGroup>()
            .map(|group| (group, group_span(file, group)))
            .collect();
        groups.sort_by_key(|(_, span)| span.pos);
        let mut nodes = Vec::new();
        inspect(tree, Node::File, |node| {
            if matches!(node, Node::Comment(_) | Node::CommentGroup(_)) {
                return false;
            }
            nodes.push(node);
            true
        });
        let mut walk = Walk {
            file,
            stack: Vec::new(),
            previous: None,
            group_node: None,
            pairs: Vec::with_capacity(groups.len()),
        };
        let mut next = groups.iter().peekable();
        for q in nodes.iter().copied().map(Some).chain([None]) {
            let (q_pos, q_line) = q.map_or((1 << 30, 0), |q| {
                let pos = tree.pos(q);
                (pos.offset(), file.line(pos))
            });
            while let Some(&(group, span)) = next.next_if(|(_, span)| span.end <= q_pos) {
                walk.place(group, span, q, q_line);
            }
            let (Some(q), Some(_)) = (q, next.peek()) else {
                break;
            };
            walk.pass(q);
        }
        Self { pairs: walk.pairs }
    }

    /// The groups that belong to `root` or to a node below it, in
    /// source order: Go's `CommentMap.Filter(root).Comments()`.
    #[must_use]
    pub fn filter(&self, tree: &Tree, root: Node) -> Vec<Id<CommentGroup>> {
        let mut below = HashSet::new();
        inspect(tree, root, |node| {
            below.insert(node);
            true
        });
        self.pairs
            .iter()
            .filter(|(_, node)| below.contains(node))
            .map(|&(group, _)| group)
            .collect()
    }
}
