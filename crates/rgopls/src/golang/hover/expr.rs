//! The hover of an expression that is no name and no constant: what
//! kind of expression it is, and its type.

use gosyntax::ast::{ExprId, Node};
use gotypes::{Spelling, TypeId, type_string};

use super::super::enclosing::description;
use super::{File, Hover, Told, Types, Unbuilt, renamed};

/// The hover of the expression `x` of `file`, which has the type
/// `typ` and no value: its kind as the first sentence and its type,
/// as the file would write it, as the documentation.
pub fn typed(file: &File, types: Types<'_>, x: ExprId, typ: TypeId) -> Hover {
    let tree = file.tree();
    let node = Node::Expr(x);
    let Some(range) = file.range(tree.pos(node), tree.end(node)) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let renamed = renamed(file);
    let told = Told {
        synopsis: description(tree, x),
        documentation: type_string(types.store, Some(typ), Spelling::file(types.pkg, &renamed)),
        ..Told::default()
    };
    Hover::Told(range, Box::new(told))
}
