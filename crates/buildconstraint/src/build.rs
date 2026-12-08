//! Putting an expression together node by node.

use super::{Expr, Node, Span, index};

/// An expression that is being built. Both parsers and [`Expr::and`] add
/// to one.
#[derive(Debug, Default)]
pub struct Builder {
    text: String,
    nodes: Vec<Node>,
}

impl From<Expr> for Builder {
    fn from(expr: Expr) -> Self {
        let Expr { text, nodes } = expr;
        Self { text, nodes }
    }
}

impl Builder {
    /// Adds a tag and returns its index.
    pub fn tag(&mut self, name: &str) -> u32 {
        let span = Span {
            start: index(self.text.len()),
            len: index(name.len()),
        };
        self.text.push_str(name);
        self.push(Node::Tag(span))
    }

    /// Adds `node`, whose children are in the expression already, and
    /// returns its index.
    pub fn push(&mut self, node: Node) -> u32 {
        self.nodes.push(node);
        self.root()
    }

    /// The node added last.
    pub fn root(&self) -> u32 {
        index(self.nodes.len().saturating_sub(1))
    }

    /// Adds every node of `other` and returns the index of its root.
    pub fn graft(&mut self, other: &Expr) -> u32 {
        let nodes = index(self.nodes.len());
        let text = index(self.text.len());
        self.text.push_str(&other.text);
        let moved = other.nodes.iter().map(|&node| match node {
            Node::Tag(span) => Node::Tag(Span {
                start: span.start + text,
                len: span.len,
            }),
            Node::Not(x) => Node::Not(x + nodes),
            Node::And(x, y) => Node::And(x + nodes, y + nodes),
            Node::Or(x, y) => Node::Or(x + nodes, y + nodes),
        });
        self.nodes.extend(moved);
        self.root()
    }

    /// The expression whose root is the node added last.
    pub fn finish(self) -> Expr {
        let Self { text, nodes } = self;
        Expr { text, nodes }
    }
}
