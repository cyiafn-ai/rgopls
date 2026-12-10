//! The selection ranges of a place in a Go file: the loop of gopls's
//! `server.SelectionRange` for one position.

use gosyntax::ast::Pos;
use protocol::{MapError, Position, Range};

use super::File;
use super::enclosing::path;

/// Why a place has no selection ranges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unranged {
    /// The position is not in the file, in gopls's words.
    Position(MapError),
    /// A node of the path has no range: a node of a broken tree that
    /// has no place in the file.
    Node,
}

/// The ranges of the nodes that enclose `position` in `file`, from the
/// innermost to the file: what an editor widens a selection through.
///
/// # Errors
///
/// When the position is not in the file, or a node on the way has no
/// range.
pub fn ranges(file: &File<'_>, position: Position) -> Result<Vec<Range>, Unranged> {
    let offset = file.offset_of(position).map_err(Unranged::Position)?;
    let pos = Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
    let tree = file.tree();
    let nodes = path(tree, file.src(), pos, pos).nodes;
    nodes
        .into_iter()
        .map(|node| {
            file.range(tree.pos(node), tree.end(node))
                .ok_or(Unranged::Node)
        })
        .collect()
}
