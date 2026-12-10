//! gopls's changes to the tree of a file with syntax errors, each its
//! function of the same name in `parsego`. Each says whether it changed
//! the tree.

use gosyntax::ast::{
    BadExpr, BadStmt, BlockStmt, CallExpr, DeferStmt, Expr, ExprId, ForStmt, GoStmt, Id, Ident,
    IfStmt, Node, Pos, SelectorExpr, Stmt, SwitchStmt, Tree, replace,
};
use gosyntax::scanner::{Mode, Scanner};
use gosyntax::token::{self, Token};
use gounicode::trim_space;

use super::snippet;
use super::text::Text;

/// The tree and the text it is mended in.
pub struct Mending<'a> {
    /// The tree.
    pub tree: &'a mut Tree,
    /// The text.
    pub text: Text<'a>,
}

/// Whether `ident` is a `_` the parser made up where the text has
/// something else: gopls's `isPhantomUnderscore`.
pub fn is_phantom(text: Text<'_>, ident: Ident) -> bool {
    let byte = text.offset(ident.pos).and_then(|at| text.src.get(at));
    ident.len == 0 && byte.is_some_and(|&byte| byte != b'_')
}

/// A `defer` or `go` statement in place of the bad statement `bad`:
/// gopls's `fixDeferOrGoStmt`. The text after the keyword up to the end
/// of the statement becomes the function of a call, with a `_` after each
/// `.` that ends a line or comes before a `}`.
pub fn defer_or_go(m: &mut Mending<'_>, bad: Id<BadStmt>, parent: Option<Node>) -> bool {
    let mut scanner = Scanner::new(m.text.src, Mode::SkipComments);
    let at = Text::number(m.tree.get(bad).from);
    let (mut pos, mut tkn) = (0, Token::Illegal);
    loop {
        if tkn == Token::Eof {
            return false;
        }
        if pos >= at {
            break;
        }
        let lexeme = scanner.scan();
        (pos, tkn) = (i64::from(lexeme.pos) + 1, lexeme.token);
    }
    if tkn != Token::Defer && tkn != Token::Go {
        return false;
    }
    let Some(found) = call_text(m.text, &mut scanner) else {
        return false;
    };
    let Some(fun) = snippet::expr(m.tree, m.text, Text::pos(found.from), &found.text) else {
        return false;
    };
    let to = Text::pos(found.to);
    let call = m.tree.push(CallExpr {
        fun,
        lparen: to,
        rparen: to,
        ..CallExpr::default()
    });
    let stmt: Node = if tkn == Token::Defer {
        let defer_pos = Text::pos(pos);
        m.tree.push(DeferStmt { defer_pos, call }).into()
    } else {
        let go_pos = Text::pos(pos);
        m.tree.push(GoStmt { go_pos, call }).into()
    };
    parent.is_some_and(|parent| replace(m.tree, parent, bad.into(), stmt))
}

/// The text of the call of a `defer` or `go` statement, with gopls's
/// `_` added, and where it starts and ends.
struct CallText {
    text: Vec<u8>,
    from: i64,
    to: i64,
}

/// `call`, which starts at the place `from`, with a `_` put at each
/// place of `phantoms`, in order, and after it for a place past its end.
fn with_phantoms(call: &[u8], from: i64, phantoms: Vec<i64>) -> Vec<u8> {
    let mut out = Vec::with_capacity(call.len() + phantoms.len());
    let mut phantoms = phantoms.into_iter().peekable();
    for (at, &byte) in (from..).zip(call) {
        if phantoms.next_if_eq(&at).is_some() {
            out.push(b'_');
        }
        out.push(byte);
    }
    if phantoms.peek().is_some() {
        out.push(b'_');
    }
    out
}

/// Reads the call of a `defer` or `go` statement from the token after the
/// keyword, as the loop `FindTo` of gopls's `fixDeferOrGoStmt` does.
fn call_text(text: Text<'_>, scanner: &mut Scanner<'_>) -> Option<CallText> {
    let (mut from, mut last) = (0, 0);
    let (mut last_token, mut depth) = (Token::Illegal, 0_i64);
    let mut phantoms = Vec::new();
    let to = loop {
        let lexeme = scanner.scan();
        let tkn = lexeme.token;
        let to = i64::from(lexeme.pos) + 1;
        if from == 0 {
            from = to;
        }
        if tkn == Token::Eof || (tkn == Token::Semicolon && depth == 0) {
            break to;
        }
        if tkn == Token::Lbrace {
            depth += 1;
        }
        let new_line = text.line(Text::pos(to)) > text.line(Text::pos(last));
        if last_token == Token::Period && (tkn == Token::Rbrace || new_line) {
            phantoms.push(last + 1);
            if depth == 0 {
                break last + 1;
            }
        }
        (last_token, last) = (tkn, to);
        if tkn == Token::Rbrace {
            depth -= 1;
            if depth <= 0 {
                break to + i64::from(depth == 0);
            }
        }
    };
    let (start, end) = text.offsets(Text::pos(from), Text::pos(to))?;
    if from == 0 || start >= text.src.len() || to == 0 || end >= text.src.len() {
        return None;
    }
    let call = with_phantoms(text.src.get(start..end)?, from, phantoms);
    Some(CallText {
        text: call,
        from,
        to,
    })
}

/// An array type in place of the bad expression `bad`: gopls's
/// `fixArrayType`, which parses the text of `bad` as a composite literal.
pub fn array_type(m: &mut Mending<'_>, bad: Id<BadExpr>, parent: Option<Node>) -> bool {
    let BadExpr { from, to } = m.tree.get(bad);
    let Some((start, end)) = m.text.offsets(from, to) else {
        return false;
    };
    let mut text = trim_space(m.text.src.get(start..end).unwrap_or_default()).to_vec();
    if text.ends_with(b"]") {
        text.push(b'_');
    }
    text.extend_from_slice(b"{}");
    let Some(expr) = snippet::expr(m.tree, m.text, from, &text) else {
        return false;
    };
    let Expr::CompositeLit(lit) = expr.kind() else {
        return false;
    };
    let Some(ty) = m.tree.get(lit).ty else {
        return false;
    };
    let Expr::ArrayType(_) = ty.kind() else {
        return false;
    };
    parent.is_some_and(|parent| replace(m.tree, parent, bad.into(), ty.into()))
}

/// The init statement of an `if`, `for` or `switch` made of the bad
/// expression in the place of its condition: gopls's `fixInitStmt`.
pub fn init_stmt(m: &mut Mending<'_>, bad: Id<BadExpr>, parent: Option<Node>) -> bool {
    let BadExpr { from, to } = m.tree.get(bad);
    if !from.is_valid() || !to.is_valid() {
        return false;
    }
    let Some((start, end)) = m.text.offsets(from, to) else {
        return false;
    };
    let src = m.text.src.get(start..end).unwrap_or_default();
    let Some(stmt) = snippet::stmt(m.tree, m.text, from, src) else {
        return false;
    };
    let near_end = (m.text.end() - 1).max(1);
    let pos = Text::pos(Text::number(m.tree.end(stmt)).min(near_end));
    let Some(Node::Stmt(parent)) = parent else {
        return false;
    };
    let busy = if let Stmt::If(id) = parent.kind() {
        m.tree.get(id).init
    } else if let Stmt::For(id) = parent.kind() {
        m.tree.get(id).init
    } else if let Stmt::Switch(id) = parent.kind() {
        m.tree.get(id).init
    } else {
        return false;
    };
    if busy.is_some() {
        return false;
    }
    let mut cond = || -> ExprId { m.tree.push(Ident { pos, len: 0 }).into() };
    if let Stmt::If(id) = parent.kind() {
        let node = IfStmt {
            init: Some(stmt),
            cond: cond(),
            ..m.tree.get(id)
        };
        m.tree.set(id, node);
    } else if let Stmt::For(id) = parent.kind() {
        let node = ForStmt {
            init: Some(stmt),
            cond: Some(cond()),
            ..m.tree.get(id)
        };
        m.tree.set(id, node);
    } else if let Stmt::Switch(id) = parent.kind() {
        let node = SwitchStmt {
            init: Some(stmt),
            tag: None,
            ..m.tree.get(id)
        };
        m.tree.set(id, node);
    }
    true
}

/// The keyword written right after the `.` of `sel` in place of the `_`
/// the parser made up there: gopls's `fixPhantomSelector`.
pub fn phantom_selector(m: &mut Mending<'_>, sel: Id<SelectorExpr>) -> bool {
    let node = m.tree.get(sel);
    let ident = m.tree.get(node.sel);
    if !is_phantom(m.text, ident) {
        return false;
    }
    if Text::number(ident.pos) != Text::number(m.tree.end(node.x)) + 1 {
        return false;
    }
    let Some(len) = keyword(m.text, ident.pos) else {
        return false;
    };
    let named = m.tree.push(Ident {
        pos: ident.pos,
        len,
    });
    replace(m.tree, sel.into(), node.sel.into(), named.into())
}

/// The length of the keyword at `pos`: gopls's `readKeyword`, which reads
/// lower-case letters, at most 15.
fn keyword(text: Text<'_>, pos: Pos) -> Option<u32> {
    let rest = text.src.get(text.offset(pos)?..)?;
    let len = rest
        .iter()
        .take_while(|byte| byte.is_ascii_lowercase())
        .count();
    let word = rest.get(..len)?;
    (len <= 15 && token::lookup(word).is_keyword()).then(|| u32::try_from(len).ok())?
}

/// The closing brace of an empty `switch` or `select` moved to the start
/// of the next line: gopls's `fixEmptySwitch`.
pub fn empty_switch(m: &mut Mending<'_>, body: Id<BlockStmt>) -> bool {
    let mut block = m.tree.get(body);
    if !block.list.is_empty() || !block.rbrace.is_valid() {
        return false;
    }
    let Some(at) = m.text.offset(block.rbrace) else {
        return false;
    };
    if m.text.src.get(at) == Some(&b'}') {
        return false;
    }
    let line = m.text.line(block.rbrace);
    if line >= m.text.line_count() {
        return false;
    }
    let Some(start) = m.text.line_start(line + 1) else {
        return false;
    };
    block.rbrace = start;
    m.tree.set(body, block);
    true
}
