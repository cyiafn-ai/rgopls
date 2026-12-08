//! Binary expressions: where blanks go around the operators.
//!
//! Operators of the precedences 1 to 3 always have blanks around them.
//! Those of 4 (`+ - | ^`) and 5 (`* / % << >> & &^`) have them at depth
//! 1 and lose them at a greater depth, unless an operand in their chain
//! starts with an operator that would join the one before it into
//! another token (`/*`, `&&`, `&^`, `++`, `--`). An operand of another
//! precedence is one level deeper, which is why `a + b*c` has blanks
//! around the `+` alone.
//!
//! Go gets there with a number, the cutoff: `walkBinary` gives the
//! highest precedence of an operator with such an operand and whether
//! the chain has operators of 4 and of 5, `cutoff` makes of them the
//! precedence below which operators get blanks, and trees built by hand
//! can have any operand anywhere. In a tree of the parser an operand
//! without parentheses binds at least as tight as its operator on the
//! left and tighter on the right. So a chain with an operator of 5 on
//! top has none of 4, an operator of 5 can only join `*`, `&` or `^`,
//! and what is left of the cutoff is the rule above: [`has_blanks`].

use gosyntax::ast::{BinaryExpr, Expr, ExprId, Tree};
use gosyntax::token::Token;

use super::Printer;
use super::exprs::expr0;
use super::items::{set_pos, space, token};
use super::lists::linebreak;
use super::space::Space;

/// Whether the operator `op` and the unary operator `unary` after it
/// would read as one token, or as the start of a comment.
const fn clashes(op: Token, unary: Token) -> bool {
    matches!(
        (op, unary),
        (Token::Quo, Token::Mul)
            | (Token::And, Token::And | Token::Xor)
            | (Token::Add, Token::Add)
            | (Token::Sub, Token::Sub)
    )
}

/// Whether the operator of `e` clashes with its right operand, or an
/// operator does in the chain of a right operand that is a binary
/// expression. Those bind tighter each time, so they are five deep at
/// most.
fn own_problem(tree: &Tree, e: BinaryExpr) -> bool {
    let right = e.y.kind();
    if let Expr::Binary(right) = right {
        has_problem(tree, tree.get(right))
    } else if matches!(right, Expr::Star(_)) {
        clashes(e.op, Token::Mul)
    } else if let Expr::Unary(unary) = right {
        clashes(e.op, tree.get(unary).op)
    } else {
        false
    }
}

/// Whether Go's `walkBinary` finds a problem in the chain of `e`: `e`
/// and the binary expressions that are its operands without
/// parentheses. Go's function calls itself for both operands. Here the
/// left operands, which can be a hundred thousand deep, are a loop.
fn has_problem(tree: &Tree, e: BinaryExpr) -> bool {
    let mut e = e;
    loop {
        if own_problem(tree, e) {
            return true;
        }
        let Expr::Binary(left) = e.x.kind() else {
            return false;
        };
        e = tree.get(left);
    }
}

/// Go's `prec < cutoff`: whether an operator of the precedence `prec`
/// at `depth` has blanks around it. `problem` is what [`has_problem`]
/// says of its expression.
const fn has_blanks(prec: u8, problem: bool, depth: usize) -> bool {
    prec < 4 || problem || depth == 1
}

/// Go's `diffPrec`: 0 for a binary expression of the precedence `prec`,
/// which continues a chain at the same depth, else 1.
fn diff_prec(tree: &Tree, x: ExprId, prec: u8) -> usize {
    let same = matches!(x.kind(), Expr::Binary(binary) if tree.get(binary).op.precedence() == prec);
    usize::from(!same)
}

/// Go's `reduceDepth`: parentheses undo one level of depth.
pub fn reduce_depth(depth: usize) -> usize {
    depth.saturating_sub(1).max(1)
}

/// A binary expression whose left operand is being printed, with the
/// depth that it is printed at.
#[derive(Clone, Copy, Debug)]
pub struct Open {
    x: BinaryExpr,
    depth: usize,
}

/// Go's `binaryExpr`. Go's function calls itself for a left operand
/// that is a binary expression, and walks that operand again for its
/// cutoff. The table of a generated file can be a sum of thousands of
/// strings, each the left operand of the next, so here those are a
/// loop: down the left operands, which only say where the expression
/// starts, then back up with an operator and a right operand each. On
/// the way up each expression knows whether one below it has a problem,
/// so nothing is walked twice.
pub fn binary_expr(p: &mut Printer<'_>, x: BinaryExpr, depth: usize) {
    let tree = p.source.tree;
    // The expressions of this call are above this mark. A right operand
    // puts its own above them and takes them off again.
    let mark = p.open.len();
    let mut open = Open { x, depth };
    loop {
        let prec = open.x.op.precedence();
        let left_depth = open.depth + diff_prec(tree, open.x.x, prec);
        p.open.push(open);
        let Expr::Binary(left) = open.x.x.kind() else {
            expr0(p, open.x.x, left_depth);
            break;
        };
        open = Open {
            x: tree.get(left),
            depth: left_depth,
        };
    }
    // Whether an expression that is printed, or one of its left
    // operands, has a problem.
    let mut problem = false;
    while p.open.len() > mark {
        let Some(open) = p.open.pop() else {
            break;
        };
        problem = problem || own_problem(tree, open.x);
        let blanks = has_blanks(open.x.op.precedence(), problem, open.depth);
        operator_and_right(p, open.x, blanks, open.depth);
    }
}

/// The operator of the binary expression `x` and its right operand,
/// after the left one.
fn operator_and_right(p: &mut Printer<'_>, x: BinaryExpr, print_blank: bool, depth: usize) {
    let tree = p.source.tree;
    if print_blank {
        space(p, Space::Blank);
    }
    // The line before the operator: the operator can be on the next one.
    let xline = p.pos.line;
    let yline = p.line_for(tree.pos(x.y));
    set_pos(p, x.op_pos);
    token(p, x.op);
    if xline != yline && xline > 0 && yline > 0 {
        // One line break at least, and the blank line that the source
        // may have. No blank goes after it.
        linebreak(p, yline, 1, Space::Indent, true);
        expr0(p, x.y, depth + 1);
        space(p, Space::Unindent);
        return;
    }
    if print_blank {
        space(p, Space::Blank);
    }
    expr0(p, x.y, depth + 1);
}
