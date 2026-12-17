//! Invert the condition of an `if` statement: gopls's
//! `canInvertIfCondition`, which decides whether its producer
//! applies, and `invertIfCondition`, its fix.

use gosyntax::ast::{Expr, ExprId, IfStmt, Node, Pos, Stmt};
use gosyntax::token::Token;

use super::super::File;
use super::super::find::innermost;
use super::fixes::{Edit, Fixed};
use super::{Action, Ask, fix};

/// The innermost `if` statement around the selection `(start, end)`
/// of `file`, if it has an `else` block, or gopls's error.
fn statement(file: &File, (start, end): (Pos, Pos)) -> Result<IfStmt, &'static str> {
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), start, end);
    let found = path.iter().rev().find_map(|&node| {
        let Node::Stmt(stmt) = node else {
            return None;
        };
        let Stmt::If(stmt) = stmt.kind() else {
            return None;
        };
        Some(tree.get(stmt))
    });
    let stmt = found.ok_or("not an if statement")?;
    let els = stmt.els.ok_or("else clause required")?;
    if matches!(els.kind(), Stmt::If(_)) {
        return Err("else-if not supported");
    }
    Ok(stmt)
}

/// "Invert 'if' condition", for a selection in an `if` statement with
/// an `else` block.
pub(super) fn invert_if(ask: &Ask<'_>) -> Vec<Action> {
    if statement(ask.file, ask.span).is_err() {
        return Vec::new();
    }
    vec![fix(
        "refactor.rewrite.invertIf",
        "Invert 'if' condition",
        "invert_if_condition",
    )]
}

/// The text of `file` from `start` up to `end`.
fn text(file: &File, start: Pos, end: Pos) -> String {
    let bytes = file.src().get(start.offset()..end.offset());
    String::from_utf8_lossy(bytes.unwrap_or_default()).into_owned()
}

/// The edits that invert the condition of the `if` statement at the
/// selection `span` of `file` and swap its blocks: gopls's
/// `invertIfCondition`. When the `else` block ends in a return, its
/// statements follow the statement instead.
pub(super) fn inverted(file: &File, span: (Pos, Pos)) -> Fixed {
    let stmt = match statement(file, span) {
        Ok(stmt) => stmt,
        Err(error) => return Fixed::Failed(error.to_owned()),
    };
    let tree = file.tree();
    let body = tree.get(stmt.body);
    let Some(els) = stmt.els else {
        return Fixed::Failed("else clause required".to_owned());
    };
    let Stmt::Block(block) = els.kind() else {
        let error = "unable to figure out whether this ends with return: *ast.BadStmt";
        return Fixed::Failed(error.to_owned());
    };
    let last = tree.list(tree.get(block).list).last();
    let returns = last.is_some_and(|last| matches!(last.kind(), Stmt::Return(_)));
    let (els_pos, els_end) = (tree.pos(els), tree.end(els));
    let after_body = body.rbrace.plus(1);
    let replace_else = if returns {
        let line_start = file
            .line_start(file.line(stmt.if_pos))
            .map_or(0, Pos::offset);
        let indent = "\t".repeat(stmt.if_pos.offset().saturating_sub(line_start));
        let inside = text(file, body.lbrace.plus(1), body.rbrace);
        let standalone = inside.trim().replace("\n\t", "\n");
        Edit {
            start: after_body,
            end: els_end,
            new: format!("\n\n{indent}{standalone}"),
        }
    } else {
        Edit {
            start: els_pos,
            end: els_end,
            new: text(file, body.lbrace, after_body),
        }
    };
    let replace_body = Edit {
        start: body.lbrace,
        end: after_body,
        new: text(file, els_pos, els_end),
    };
    let replace_cond = Edit {
        start: tree.pos(stmt.cond),
        end: tree.end(stmt.cond),
        new: condition(file, stmt.cond),
    };
    Fixed::Edits(vec![replace_cond, replace_body, replace_else])
}

/// `!(` and `)` around the text of `cond`: gopls's `dumbInvert`.
fn negated(file: &File, cond: ExprId) -> String {
    let tree = file.tree();
    format!("!({})", text(file, tree.pos(cond), tree.end(cond)))
}

/// `op` with the white space after it in the text from `op_pos` up to
/// `next`, spelled `new` instead.
fn respelled(file: &File, (op_pos, next): (Pos, Pos), op: Token, new: &str) -> String {
    let old = text(file, op_pos, next);
    format!("{new}{}", old.get(op.as_str().len()..).unwrap_or_default())
}

/// The comparisons and their negations.
const NEGATIONS: [(Token, &str); 6] = [
    (Token::Eql, "!="),
    (Token::Lss, ">="),
    (Token::Gtr, "<="),
    (Token::Neq, "=="),
    (Token::Leq, ">"),
    (Token::Geq, "<"),
];

/// The text of the inverse of the condition `cond`: gopls's
/// `invertCondition`.
fn condition(file: &File, cond: ExprId) -> String {
    let tree = file.tree();
    let (pos, end) = (tree.pos(cond), tree.end(cond));
    let old = text(file, pos, end);
    match cond.kind() {
        Expr::Ident(_)
        | Expr::Paren(_)
        | Expr::Call(_)
        | Expr::Star(_)
        | Expr::Index(_)
        | Expr::IndexList(_)
        | Expr::Selector(_) => match old.as_str() {
            "true" => "false".to_owned(),
            "false" => "true".to_owned(),
            _ => format!("!{old}"),
        },
        Expr::Unary(unary) => {
            let unary = tree.get(unary);
            if unary.op != Token::Not {
                return negated(file, cond);
            }
            let mut inverse = unary.x;
            if let Expr::Paren(paren) = inverse.kind() {
                let inner = tree.get(paren).x;
                if file.line(tree.pos(inner)) == file.line(tree.end(inner)) {
                    inverse = inner;
                }
            }
            text(file, tree.pos(inverse), tree.end(inverse))
        }
        Expr::Binary(binary) => {
            let binary = tree.get(binary);
            if matches!(binary.op, Token::Land | Token::Lor) {
                return and_or(file, cond);
            }
            let found = NEGATIONS.iter().find(|&&(op, _)| op == binary.op);
            let Some(&(_, negation)) = found else {
                return negated(file, cond);
            };
            let y = tree.pos(binary.y);
            let before = text(file, pos, binary.op_pos);
            let op = respelled(file, (binary.op_pos, y), binary.op, negation);
            format!("{before}{op}{}", text(file, y, end))
        }
        Expr::Bad(_)
        | Expr::Ellipsis(_)
        | Expr::BasicLit(_)
        | Expr::FuncLit(_)
        | Expr::CompositeLit(_)
        | Expr::Slice(_)
        | Expr::TypeAssert(_)
        | Expr::KeyValue(_)
        | Expr::ArrayType(_)
        | Expr::StructType(_)
        | Expr::FuncType(_)
        | Expr::InterfaceType(_)
        | Expr::MapType(_)
        | Expr::ChanType(_) => negated(file, cond),
    }
}

/// The inverse of `cond`, a `&&` or `||`, by De Morgan's laws:
/// gopls's `invertAndOr`.
fn and_or(file: &File, cond: ExprId) -> String {
    let tree = file.tree();
    let Expr::Binary(binary) = cond.kind() else {
        return negated(file, cond);
    };
    let binary = tree.get(binary);
    let opposite = if binary.op == Token::Land { "||" } else { "&&" };
    let space = text(file, tree.end(binary.x), binary.op_pos);
    let (x, y) = (condition(file, binary.x), condition(file, binary.y));
    let op = respelled(
        file,
        (binary.op_pos, tree.pos(binary.y)),
        binary.op,
        opposite,
    );
    format!("{x}{space}{op}{y}")
}
