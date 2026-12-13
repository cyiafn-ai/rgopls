//! The object at a place of a checked file: gopls's `objectsAt`,
//! which its answers about a place start from.

use gocheck::{Declared, FileInfo};
use gosyntax::ast::{Expr, Id, Ident, Node, Stmt, StmtId, Tree};
use gotypes::ObjId;

/// Something with the identifier that names it.
pub type Named<T> = (T, Id<Ident>);

/// The object an identifier declares or refers to: Go's
/// `Info.ObjectOf`.
#[must_use]
pub fn object_of(info: &FileInfo, id: Id<Ident>) -> Option<ObjId> {
    let declared = info.def(id).and_then(Declared::object);
    declared.or_else(|| info.use_of(id))
}

/// The name `v` of the type switch `stmt` when it is written
/// `switch v := x.(type)`, and the body of the switch.
fn switched_name(tree: &Tree, stmt: StmtId) -> Option<Named<StmtId>> {
    let Stmt::TypeSwitch(switch) = stmt.kind() else {
        return None;
    };
    let switch = tree.get(switch);
    let Stmt::Assign(assign) = switch.assign.kind() else {
        return None;
    };
    let assign = tree.get(assign);
    let (&[lhs], &[rhs]) = (tree.list(assign.lhs), tree.list(assign.rhs)) else {
        return None;
    };
    let (Expr::Ident(name), Expr::TypeAssert(_)) = (lhs.kind(), rhs.kind()) else {
        return None;
    };
    Some((switch.body.into(), name))
}

/// The variable that the first clause with one declares for `id`
/// when it is the name of the innermost type switch among `around`:
/// the first of gopls's `typeSwitchVars`. gopls answers the same for
/// a name that means the variable of any clause; each is declared at
/// the name of the switch, so its own variable leads to the same
/// place.
fn clause_var(tree: &Tree, info: &FileInfo, around: &[Node], id: Id<Ident>) -> Option<ObjId> {
    let innermost = around.iter().rev().find_map(|&node| {
        let Node::Stmt(stmt) = node else {
            return None;
        };
        matches!(stmt.kind(), Stmt::TypeSwitch(_)).then_some(stmt)
    });
    let (body, name) = switched_name(tree, innermost?)?;
    let Stmt::Block(body) = body.kind() else {
        return None;
    };
    let clauses = tree.list(tree.get(body).list).iter();
    let mut vars = clauses.filter_map(|&clause| info.clause_var(clause));
    vars.next().filter(|_| name == id)
}

/// The object at the innermost node `path` ends with, and the
/// identifier that names it there.
///
/// The first answer of gopls's `objectsAt`. The `*` of `*T` or `*p`
/// stands for its operand, and a
/// name of a type switch `switch v := x.(type)` for the variable of
/// its first clause. Nothing where the node is no identifier, which
/// includes the path of an import, or means no object.
#[must_use]
pub fn at(tree: &Tree, info: &FileInfo, path: &[Node]) -> Option<Named<ObjId>> {
    let Some(&Node::Expr(x)) = path.last() else {
        return None;
    };
    let operand = if let Expr::Star(star) = x.kind() {
        tree.get(star).x
    } else {
        x
    };
    let Expr::Ident(id) = operand.kind() else {
        return None;
    };
    let object = clause_var(tree, info, path, id).or_else(|| object_of(info, id))?;
    Some((object, id))
}
