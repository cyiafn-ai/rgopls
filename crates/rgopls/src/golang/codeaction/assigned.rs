//! Whether a use of a variable may change it: x/tools'
//! `typesinternal.IsAssignedOrAddressTaken`.

use gosyntax::ast::{Expr, ExprId, Id, Node, SelectorExpr, Stmt, Tree};
use gosyntax::token::Token;
use gotypes::{SelectionKind, Type, under};

use super::{Typed, Unbuilt};

/// Whether the type of `x` is an array type.
fn is_array(typed: Typed<'_>, x: ExprId) -> bool {
    let store = typed.store;
    let typ = typed
        .info
        .type_of(x)
        .and_then(|found| under(store, found.typ));
    typ.is_some_and(|typ| matches!(store.types.get(typ), Type::Array(_)))
}

/// Whether the type `typ` is a pointer once its underlying type is
/// taken.
fn is_pointer(typed: Typed<'_>, typ: gotypes::TypeId) -> bool {
    let store = typed.store;
    under(store, typ).is_some_and(|typ| matches!(store.types.get(typ), Type::Pointer(_)))
}

/// Whether `x.sel`, with `x` an lvalue, is one, or what it says of
/// `x` at once: `Some` when the selection decides.
fn through_selector(typed: Typed<'_>, selector: Id<SelectorExpr>) -> Result<Option<bool>, Unbuilt> {
    let Some(selection) = typed.info.selection(selector) else {
        return Ok(None);
    };
    if selection.indirect {
        return Ok(Some(false));
    }
    if selection.kind != SelectionKind::MethodVal {
        return Ok(None);
    }
    let store = typed.store;
    let method = store
        .objects
        .get(selection.obj)
        .and_then(|object| object.typ);
    let Some(Type::Signature(sig)) = method.map(|typ| store.types.get(typ)) else {
        return Ok(Some(false));
    };
    let recv = store.types.signature(sig).recv;
    let recv = recv.and_then(|recv| store.objects.get(recv)?.typ);
    if recv.is_some_and(|recv| is_pointer(typed, recv)) {
        if selection.index.as_slice().len() > 1 {
            return Err(Unbuilt("methods of embedded fields"));
        }
        if !is_pointer(typed, selection.recv) {
            return Ok(Some(true));
        }
    }
    Ok(Some(false))
}

/// The operand of `x` if it is an index or a slice expression.
fn indexed(tree: &Tree, x: ExprId) -> Option<ExprId> {
    if let Expr::Index(index) = x.kind() {
        return Some(tree.get(index).x);
    }
    let Expr::Slice(slice) = x.kind() else {
        return None;
    };
    Some(tree.get(slice).x)
}

/// Where the aggregate that `path`'s last node is a part of ends:
/// the index in `path` of the outermost lvalue of which it is a part,
/// or what the selection there decides.
fn outermost(tree: &Tree, typed: Typed<'_>, path: &[Node]) -> Result<Result<usize, bool>, Unbuilt> {
    let mut at = path.len().saturating_sub(1);
    while let Some(parent) = at.checked_sub(1) {
        let (Some(&Node::Expr(x)), Some(&Node::Expr(around))) = (path.get(at), path.get(parent))
        else {
            break;
        };
        if let Expr::Selector(selector) = around.kind() {
            if tree.get(selector).x != x {
                break;
            }
            if let Some(decided) = through_selector(typed, selector)? {
                return Ok(Err(decided));
            }
        } else if let Some(inner) = indexed(tree, around) {
            if inner != x {
                break;
            }
            if !is_array(typed, x) {
                return Ok(Err(false));
            }
        } else if !matches!(around.kind(), Expr::Paren(_)) {
            break;
        }
        at = parent;
    }
    Ok(Ok(at))
}

/// Whether the identifier at the end of `path`, the nodes from the
/// file down to it, is assigned, incremented or has its address
/// taken, as a part of an lvalue or alone.
///
/// # Errors
///
/// [`Unbuilt`] where that needs the fields a method of an embedded
/// field is reached through.
pub(super) fn assigned(tree: &Tree, typed: Typed<'_>, path: &[Node]) -> Result<bool, Unbuilt> {
    let at = match outermost(tree, typed, path)? {
        Ok(at) => at,
        Err(decided) => return Ok(decided),
    };
    let (Some(&Node::Expr(x)), Some(&parent)) =
        (path.get(at), at.checked_sub(1).and_then(|at| path.get(at)))
    else {
        return Ok(false);
    };
    if let Node::Expr(around) = parent {
        return Ok(matches!(around.kind(), Expr::Unary(unary)
            if tree.get(unary).x == x && tree.get(unary).op == Token::And));
    }
    let Node::Stmt(stmt) = parent else {
        return Ok(false);
    };
    if let Stmt::Assign(assign) = stmt.kind() {
        let assign = tree.get(assign);
        if !tree.list(assign.lhs).contains(&x) {
            return Ok(false);
        }
        if assign.tok != Token::Define {
            return Ok(true);
        }
        let Expr::Ident(id) = x.kind() else {
            return Ok(false);
        };
        return Ok(typed.info.use_of(id).is_some());
    }
    if let Stmt::Range(range) = stmt.kind() {
        let range = tree.get(range);
        return Ok((range.key == Some(x) || range.value == Some(x)) && range.tok == Token::Assign);
    }
    Ok(matches!(stmt.kind(), Stmt::IncDec(inc) if tree.get(inc).x == x))
}
