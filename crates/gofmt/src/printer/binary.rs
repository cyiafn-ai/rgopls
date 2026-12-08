//! Binary expressions: where blanks go around the operators.
//!
//! Operators of the precedences 1 to 3 always have blanks around them.
//! Those of 4 (`+ - | ^`) and 5 (`* / % << >> & &^`) have them when
//! their precedence is below the cutoff of the whole expression:
//!
//! - an operand that starts with an operator which would join the one
//!   before it into another token (`/*`, `&&`, `&^`, then `++`, `--`)
//!   sets the cutoff just above that operator;
//! - an expression with operators of both 4 and 5 has blanks around the
//!   4s only, and none at a depth above 1;
//! - any other has blanks around all at depth 1 and none above.

use gosyntax::ast::{BinaryExpr, Expr, ExprId, Tree};
use gosyntax::token::Token;

use super::Printer;
use super::exprs::expr1;
use super::items::{set_pos, space, token};
use super::lists::linebreak;
use super::space::Space;

/// What `walkBinary` finds in a binary expression and the binary
/// expressions that are its operands without parentheses.
#[derive(Clone, Copy, Debug, Default)]
struct Mix {
    has4: bool,
    has5: bool,
    /// The highest precedence of an operator that would join the start
    /// of its right operand.
    max_problem: u8,
}

impl Mix {
    fn add(&mut self, other: Self) {
        self.has4 |= other.has4;
        self.has5 |= other.has5;
        self.max_problem = self.max_problem.max(other.max_problem);
    }
}

/// The precedence that the operator `op` has when the unary operator
/// `unary` after it would read as one token with it, or as the start of
/// a comment.
const fn clash(op: Token, unary: Token) -> u8 {
    let pair = (op, unary);
    if matches!(
        pair,
        (Token::Quo, Token::Mul) | (Token::And, Token::And | Token::Xor)
    ) {
        5
    } else if matches!(pair, (Token::Add, Token::Add) | (Token::Sub, Token::Sub)) {
        4
    } else {
        0
    }
}

/// What a binary expression adds to the [`Mix`] of the chain it is in:
/// its operator, and its right operand. A right operand that is a binary
/// expression counts only with a higher precedence than `e`, so these
/// are five deep at most.
fn own_mix(tree: &Tree, e: BinaryExpr) -> Mix {
    let prec = e.op.precedence();
    let mut mix = Mix {
        has4: prec == 4,
        has5: prec == 5,
        max_problem: 0,
    };
    let right = e.y.kind();
    if let Expr::Binary(right) = right {
        let right = tree.get(right);
        if right.op.precedence() > prec {
            mix.add(walk_binary(tree, right));
        }
    } else if matches!(right, Expr::Star(_)) {
        mix.max_problem = clash(e.op, Token::Mul);
    } else if let Expr::Unary(unary) = right {
        mix.max_problem = clash(e.op, tree.get(unary).op);
    }
    mix
}

/// The left operand of `e` if `walkBinary` goes into it: a binary
/// expression whose precedence is not lower.
fn left_in_chain(tree: &Tree, e: BinaryExpr) -> Option<BinaryExpr> {
    let Expr::Binary(left) = e.x.kind() else {
        return None;
    };
    Some(tree.get(left)).filter(|left| left.op.precedence() >= e.op.precedence())
}

/// Go's `walkBinary`. Go's function calls itself for both operands.
/// Here the left operands, which can be a hundred thousand deep, are a
/// loop.
fn walk_binary(tree: &Tree, e: BinaryExpr) -> Mix {
    let mut mix = own_mix(tree, e);
    let mut e = e;
    while let Some(left) = left_in_chain(tree, e) {
        mix.add(own_mix(tree, left));
        e = left;
    }
    mix
}

/// Go's `cutoff` for what `walkBinary` found: operators below this
/// precedence get blanks.
const fn cutoff_of(mix: Mix, depth: usize) -> u8 {
    if mix.max_problem > 0 {
        mix.max_problem + 1
    } else if depth != 1 {
        4
    } else if mix.has4 && mix.has5 {
        5
    } else {
        6
    }
}

/// Go's `cutoff`.
pub fn cutoff(tree: &Tree, e: BinaryExpr, depth: usize) -> u8 {
    cutoff_of(walk_binary(tree, e), depth)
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
/// the way up each expression has the [`Mix`] of its left operand at
/// hand, so nothing is walked twice.
pub fn binary_expr(p: &mut Printer<'_>, x: BinaryExpr, cutoff_of_x: u8, depth: usize) {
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
            expr1(p, open.x.x, prec, left_depth);
            break;
        };
        open = Open {
            x: tree.get(left),
            depth: left_depth,
        };
    }
    // What `walkBinary` finds in the left operand, if it goes there.
    let mut below: Option<Mix> = None;
    while p.open.len() > mark {
        let Some(open) = p.open.pop() else {
            break;
        };
        let mut mix = own_mix(tree, open.x);
        if let Some(below) = below.filter(|_| left_in_chain(tree, open.x).is_some()) {
            mix.add(below);
        }
        below = Some(mix);
        // The cutoff of `x` is its caller's, which Go's `expr1` takes
        // the same way.
        let top = p.open.len() == mark;
        let cutoff = if top {
            cutoff_of_x
        } else {
            cutoff_of(mix, open.depth)
        };
        operator_and_right(p, open.x, cutoff, open.depth);
    }
}

/// The operator of the binary expression `x` and its right operand,
/// after the left one.
fn operator_and_right(p: &mut Printer<'_>, x: BinaryExpr, cutoff: u8, depth: usize) {
    let tree = p.source.tree;
    let prec = x.op.precedence();
    let print_blank = prec < cutoff;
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
        expr1(p, x.y, prec + 1, depth + 1);
        space(p, Space::Unindent);
        return;
    }
    if print_blank {
        space(p, Space::Blank);
    }
    expr1(p, x.y, prec + 1, depth + 1);
}
