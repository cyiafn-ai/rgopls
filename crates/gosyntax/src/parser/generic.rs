//! Telling a type parameter list from an array length in `type T[...`.
//!
//! Both routines walk a tree that can be as deep as the nesting limit, so
//! they loop where Go's recurse.

use super::state::Parser;
use crate::ast::{BinaryExpr, CallExpr, Expr, ExprId, Id, Ident, ParenExpr, StarExpr};
use crate::token::Token;

/// An expression taken apart as a type parameter: its name, and its
/// bound if anything follows the name.
#[derive(Clone, Copy)]
pub struct NameAndType {
    pub name: Id<Ident>,
    pub ty: Option<ExprId>,
}

/// Whether an expression of this kind is a type written out.
const fn is_composite_type(kind: Expr) -> bool {
    matches!(
        kind,
        Expr::ArrayType(_)
            | Expr::StructType(_)
            | Expr::FuncType(_)
            | Expr::InterfaceType(_)
            | Expr::MapType(_)
            | Expr::ChanType(_)
    )
}

/// Whether `x` can only be a type element, in parentheses or not. It is
/// false for what could also be an ordinary expression.
fn is_type_elem(p: &Parser<'_>, x: ExprId) -> bool {
    let mut pending = vec![x];
    while let Some(x) = pending.pop() {
        let kind = x.kind();
        if is_composite_type(kind) {
            return true;
        }
        if let Expr::Unary(unary) = kind {
            if p.tree.get(unary).op == Token::Tilde {
                return true;
            }
        } else if let Expr::Binary(binary) = kind {
            let binary = p.tree.get(binary);
            pending.extend([binary.y, binary.x]);
        } else if let Expr::Paren(paren) = kind {
            pending.push(p.tree.get(paren).x);
        }
    }
    false
}

/// Splits the product `name * y` into the name and the pointer type `*y`.
fn split_product(p: &mut Parser<'_>, id: Id<BinaryExpr>, force: bool) -> Option<NameAndType> {
    let binary = p.tree.get(id);
    let Expr::Ident(name) = binary.x.kind() else {
        return None;
    };
    if binary.op != Token::Mul || !(force || is_type_elem(p, binary.y)) {
        return None;
    }
    let star = binary.op_pos;
    let ty = Some(p.expr(StarExpr { star, x: binary.y }));
    Some(NameAndType { name, ty })
}

/// Splits the call `name(arg)` into the name and the type `(arg)`.
/// Unlike the Go compiler, this keeps the parentheses.
fn split_call(p: &mut Parser<'_>, id: Id<CallExpr>, force: bool) -> Option<NameAndType> {
    let call = p.tree.get(id);
    let (Expr::Ident(name), &[arg]) = (call.fun.kind(), p.tree.list(call.args)) else {
        return None;
    };
    if call.ellipsis.is_valid() || !(force || is_type_elem(p, arg)) {
        return None;
    }
    let paren = ParenExpr {
        lparen: call.lparen,
        x: arg,
        rparen: call.rparen,
    };
    let ty = Some(p.expr(paren));
    Some(NameAndType { name, ty })
}

/// Splits `x` into a name and what follows it, where `x` has no `|` at
/// the top: `P`, `P *E` read as a product, or `P (E)` read as a call.
fn split_operand(p: &mut Parser<'_>, x: ExprId, force: bool) -> Option<NameAndType> {
    if let Expr::Ident(name) = x.kind() {
        Some(NameAndType { name, ty: None })
    } else if let Expr::Binary(binary) = x.kind() {
        split_product(p, binary, force)
    } else if let Expr::Call(call) = x.kind() {
        split_call(p, call, force)
    } else {
        None
    }
}

/// Splits `x` into a name and a type if it can be written as `name type`.
/// The split happens only if the type is a type element or `force` is
/// set. A lone name has no type, and anything else gives nothing.
///
/// ```text
/// x           force    name    type
/// P*[]int     T/F      P       *[]int
/// P*E         T        P       *E
/// P*E         F        -       -
/// P([]int)    T/F      P       ([]int)
/// P(E)        T        P       (E)
/// P(E)        F        -       -
/// P*E|F|~G    T/F      P       *E|F|~G
/// P*E|F|G     T        P       *E|F|G
/// P*E|F|G     F        -       -
/// ```
pub fn extract_name(p: &mut Parser<'_>, x: ExprId, mut force: bool) -> Option<NameAndType> {
    // In `a|b|c` the name is at the start of the innermost left operand,
    // and a type element anywhere to its right forces the split.
    let mut innermost: Option<Id<BinaryExpr>> = None;
    let mut operand = x;
    while let Expr::Binary(id) = operand.kind() {
        let binary = p.tree.get(id);
        if binary.op != Token::Or {
            break;
        }
        force = force || is_type_elem(p, binary.y);
        innermost = Some(id);
        operand = binary.x;
    }
    let split = split_operand(p, operand, force)?;
    let Some(id) = innermost else {
        return Some(split);
    };
    // The union keeps its nodes: only its first operand loses the name.
    let first = split.ty?;
    let binary = p.tree.get(id);
    p.tree.set(id, BinaryExpr { x: first, ..binary });
    Some(NameAndType {
        name: split.name,
        ty: Some(x),
    })
}
