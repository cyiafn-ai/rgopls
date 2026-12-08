//! Syntax trees as the parser builds them, with the two measures that Go
//! limits: how deep the tree is and how large its program would be.

use crate::ast::{Bounds, Node};

/// The deepest tree Go accepts.
pub const MAX_HEIGHT: u32 = 1000;

/// The largest program Go accepts, in instructions: 128 MiB of its 40-byte
/// instructions.
pub const MAX_SIZE: u64 = (128 << 20) / 40;

/// The most class ranges Go accepts in one pattern, all classes together:
/// 128 MiB of the two 4-byte code points it keeps for each range. A class
/// such as `\pL` has hundreds, so a pattern is far smaller than its tree.
pub const MAX_RANGES: usize = (128 << 20) / 8;

/// A node with its measures.
pub struct Tree {
    /// The node.
    pub node: Node,
    /// How many levels the tree under `node` has.
    pub height: u32,
    /// An upper bound on the instructions `node` compiles to.
    pub size: u64,
}

impl Tree {
    /// A node with nothing under it.
    pub const fn leaf(node: Node) -> Self {
        Self {
            node,
            height: 1,
            size: 1,
        }
    }

    /// A capturing group around `sub`.
    pub fn capture(index: u32, sub: Self) -> Self {
        Self {
            node: Node::Capture(index, Box::new(sub.node)),
            height: sub.height.saturating_add(1),
            size: sub.size.saturating_add(2),
        }
    }

    /// `sub` repeated. Go expands `x{2,5}` to `xx(x(x(x)?)?)?`, which is
    /// where the size comes from.
    pub fn repeat(bounds: Bounds, sub: Self) -> Self {
        let min = u64::from(bounds.min);
        let size = match bounds.max {
            None if min == 0 => sub.size.saturating_add(2),
            None => min.saturating_mul(sub.size).saturating_add(1),
            Some(max) => {
                let max = u64::from(max);
                max.saturating_mul(sub.size)
                    .saturating_add(max.saturating_sub(min))
            }
        };
        Self {
            node: Node::Repeat(bounds, Box::new(sub.node)),
            height: sub.height.saturating_add(1),
            size: size.max(1),
        }
    }

    /// The pieces one after another. A piece that is itself a concatenation
    /// is spliced in, so the tree never nests one in another.
    pub fn concat(pieces: Vec<Self>) -> Self {
        Self::join(pieces, Join::Concat)
    }

    /// The branches as alternatives, spliced like [`Tree::concat`].
    pub fn alternate(branches: Vec<Self>) -> Self {
        Self::join(branches, Join::Alternate)
    }

    fn join(mut parts: Vec<Self>, join: Join) -> Self {
        if parts.len() < 2 {
            return parts.pop().unwrap_or_else(|| Self::leaf(Node::Empty));
        }
        let mut nodes = Vec::with_capacity(parts.len());
        let mut height = 0;
        let mut size = 0_u64;
        for part in parts {
            size = size.saturating_add(part.size);
            match join.splice(part.node) {
                Ok(inner) => {
                    height = height.max(part.height.saturating_sub(1));
                    nodes.extend(inner);
                }
                Err(node) => {
                    height = height.max(part.height);
                    nodes.push(node);
                }
            }
        }
        let node = match join {
            Join::Concat => Node::Concat(nodes),
            Join::Alternate => {
                // One instruction chooses between each branch and the rest.
                let choices = u64::try_from(nodes.len()).unwrap_or(u64::MAX);
                size = size.saturating_add(choices.saturating_sub(1));
                Node::Alternate(nodes)
            }
        };
        Self {
            node,
            height: height.saturating_add(1),
            size,
        }
    }
}

/// The two ways to join a list of trees.
#[derive(Clone, Copy)]
enum Join {
    Concat,
    Alternate,
}

impl Join {
    /// The children of `node` if it is a join of the same kind, and `node`
    /// back otherwise.
    fn splice(self, node: Node) -> Result<Vec<Node>, Node> {
        match (self, node) {
            (Self::Concat, Node::Concat(inner)) | (Self::Alternate, Node::Alternate(inner)) => {
                Ok(inner)
            }
            (_, node) => Err(node),
        }
    }
}
