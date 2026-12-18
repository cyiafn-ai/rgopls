//! The tokens of the nodes of a declaration other than names and
//! comments: gopls's `tokenVisitor.inspect`, `formatString` and
//! `importSpec`.

use gosyntax::ast::{
    BasicLit, ChanType, Decl, Expr, ExprId, Id, ImportSpec, Node, Pos, Spec, Stmt, StmtId,
};
use gosyntax::literal::unquote_bytes;
use gosyntax::token::Token as Tok;

use super::idents::ident;
use super::{Kind, Mods, Scan};
use crate::golang::fmtstr::{formatted, parse, place};

/// Notes the tokens of `node`, at the top of the stack, and says
/// whether the nodes below it are looked at.
pub(super) fn node(scan: &mut Scan<'_>, node: Node) -> bool {
    match node {
        Node::Expr(x) => expr(scan, x),
        Node::Stmt(stmt) => statement(scan, stmt),
        Node::Spec(spec) => {
            if let Spec::Import(spec) = spec.kind() {
                import_spec(scan, spec);
                return false;
            }
            true
        }
        Node::Decl(decl) => match decl.kind() {
            Decl::Bad(_) => false,
            Decl::Gen(decl) => {
                let decl = scan.tree().get(decl);
                word(scan, decl.tok_pos, decl.tok, Kind::Keyword);
                true
            }
            Decl::Func(_) => true,
        },
        Node::Field(_) | Node::FieldList(_) | Node::File => true,
        Node::Comment(_) | Node::CommentGroup(_) => false,
    }
}

/// Notes the token `tok` at `pos` as `kind`.
fn word(scan: &mut Scan<'_>, pos: Pos, tok: Tok, kind: Kind) {
    scan.token(pos, tok.as_str().len(), kind, Mods::NONE);
}

/// Notes the keyword `text` at `pos`.
fn keyword_at(scan: &mut Scan<'_>, pos: Pos, text: &str) {
    scan.token(pos, text.len(), Kind::Keyword, Mods::NONE);
}

/// Notes the operator `text` at `pos`.
fn operator_at(scan: &mut Scan<'_>, pos: Pos, text: &str) {
    scan.token(pos, text.len(), Kind::Operator, Mods::NONE);
}

/// The tokens of the expression `x`.
fn expr(scan: &mut Scan<'_>, x: ExprId) -> bool {
    let tree = scan.tree();
    match x.kind() {
        Expr::Bad(_) => return false,
        Expr::Ident(id) => ident(scan, id),
        Expr::BasicLit(lit) => basic_lit(scan, tree.get(lit)),
        Expr::Binary(x) => {
            let x = tree.get(x);
            word(scan, x.op_pos, x.op, Kind::Operator);
        }
        Expr::Unary(x) => {
            let x = tree.get(x);
            word(scan, x.op_pos, x.op, Kind::Operator);
        }
        Expr::Star(x) => operator_at(scan, tree.get(x).star, "*"),
        Expr::Ellipsis(x) => operator_at(scan, tree.get(x).ellipsis, "..."),
        Expr::Call(call) => {
            let call = tree.get(call);
            if call.ellipsis.is_valid() {
                operator_at(scan, call.ellipsis, "...");
            }
        }
        Expr::ChanType(chan) => channel(scan, tree.get(chan)),
        Expr::FuncType(func) => {
            let func = tree.get(func);
            if func.func_pos.is_valid() {
                keyword_at(scan, func.func_pos, "func");
            }
        }
        Expr::InterfaceType(x) => keyword_at(scan, tree.get(x).interface_pos, "interface"),
        Expr::MapType(x) => keyword_at(scan, tree.get(x).map_pos, "map"),
        Expr::StructType(x) => keyword_at(scan, tree.get(x).struct_pos, "struct"),
        Expr::TypeAssert(x) => {
            let x = tree.get(x);
            if x.ty.is_none() {
                let pos = scan.keyword("type", x.lparen, x.rparen);
                keyword_at(scan, pos, "type");
            }
        }
        Expr::FuncLit(_)
        | Expr::CompositeLit(_)
        | Expr::Paren(_)
        | Expr::Selector(_)
        | Expr::Index(_)
        | Expr::IndexList(_)
        | Expr::Slice(_)
        | Expr::KeyValue(_)
        | Expr::ArrayType(_) => {}
    }
    true
}

/// The tokens of a channel type: `chan`, `chan<-` or `<-chan`.
fn channel(scan: &mut Scan<'_>, chan: ChanType) {
    if !chan.arrow.is_valid() {
        keyword_at(scan, chan.begin, "chan");
    } else if chan.arrow == chan.begin {
        operator_at(scan, chan.arrow, "<-");
        let value = scan.tree().pos(chan.value);
        let pos = scan.keyword("chan", chan.begin.plus(2), value);
        keyword_at(scan, pos, "chan");
    } else {
        keyword_at(scan, chan.begin, "chan");
        operator_at(scan, chan.arrow, "<-");
    }
}

/// The tokens of the statement `stmt`.
fn statement(scan: &mut Scan<'_>, stmt: StmtId) -> bool {
    let tree = scan.tree();
    match stmt.kind() {
        Stmt::Bad(_) => return false,
        Stmt::Assign(x) => {
            let x = tree.get(x);
            word(scan, x.tok_pos, x.tok, Kind::Operator);
        }
        Stmt::IncDec(x) => {
            let x = tree.get(x);
            word(scan, x.tok_pos, x.tok, Kind::Operator);
        }
        Stmt::Branch(x) => {
            let x = tree.get(x);
            word(scan, x.tok_pos, x.tok, Kind::Keyword);
        }
        Stmt::Case(x) => {
            let x = tree.get(x);
            let word = if x.list.is_empty() { "default" } else { "case" };
            keyword_at(scan, x.case_pos, word);
        }
        Stmt::Comm(x) => {
            let x = tree.get(x);
            let word = if x.comm.is_none() { "default" } else { "case" };
            keyword_at(scan, x.case_pos, word);
        }
        Stmt::Defer(x) => keyword_at(scan, tree.get(x).defer_pos, "defer"),
        Stmt::For(x) => keyword_at(scan, tree.get(x).for_pos, "for"),
        Stmt::Go(x) => keyword_at(scan, tree.get(x).go_pos, "go"),
        Stmt::Return(x) => keyword_at(scan, tree.get(x).return_pos, "return"),
        Stmt::Select(x) => keyword_at(scan, tree.get(x).select_pos, "select"),
        Stmt::Switch(x) => keyword_at(scan, tree.get(x).switch_pos, "switch"),
        Stmt::TypeSwitch(x) => keyword_at(scan, tree.get(x).switch_pos, "switch"),
        Stmt::Send(x) => operator_at(scan, tree.get(x).arrow, "<-"),
        Stmt::If(x) => {
            let x = tree.get(x);
            keyword_at(scan, x.if_pos, "if");
            if let Some(els) = x.els {
                let (from, to) = (tree.end(x.body), tree.pos(els));
                let pos = scan.keyword("else", from, to);
                keyword_at(scan, pos, "else");
            }
        }
        Stmt::Range(x) => {
            let x = tree.get(x);
            keyword_at(scan, x.for_pos, "for");
            let from = if x.tok_pos.is_valid() {
                x.tok_pos
            } else {
                x.for_pos
            };
            let pos = scan.keyword("range", from, tree.pos(x.x));
            keyword_at(scan, pos, "range");
        }
        Stmt::Decl(_) | Stmt::Empty(_) | Stmt::Labeled(_) | Stmt::Expr(_) | Stmt::Block(_) => {}
    }
    true
}

/// The tokens of a literal: a string over several lines, the parts
/// of a format string, a string or a number.
fn basic_lit(scan: &mut Scan<'_>, lit: BasicLit) {
    let value = lit.value(scan.file.src());
    let len = value.len();
    if lit.kind != Tok::String {
        scan.token(lit.pos, len, Kind::Number, Mods::NONE);
    } else if value.contains(&b'\n') {
        let end = lit.pos.plus(u32::try_from(len).unwrap_or(u32::MAX));
        scan.multiline(lit.pos, end, Kind::String);
    } else if !format_string(scan, lit, &value) {
        scan.token(lit.pos, len, Kind::String, Mods::NONE);
    }
}

/// Notes the directives of the format string `lit`, whose value as
/// Go has it is `raw`, and the text between them, where it is the
/// format of a call: gopls's `formatString`. False where it is not
/// one, and nothing is noted.
fn format_string(scan: &mut Scan<'_>, lit: BasicLit, raw: &[u8]) -> bool {
    let parent = scan.stack.len().checked_sub(2);
    let parent = parent.and_then(|at| scan.stack.get(at)).copied();
    let Some(Node::Expr(call)) = parent else {
        return false;
    };
    let Expr::Call(call) = call.kind() else {
        return false;
    };
    let (tree, typed) = (scan.tree(), scan.typed);
    let found = formatted(tree, typed.info, typed.store, tree.get(call));
    let Some(found) = found.filter(|found| found.lit.pos == lit.pos) else {
        return false;
    };
    let Ok(format) = unquote_bytes(raw) else {
        return false;
    };
    if !format.contains(&b'%') {
        return false;
    }
    let Some(operations) = parse(&format, found.at) else {
        return false;
    };
    let mut pos = lit.pos;
    for op in operations.iter().filter(|op| !op.percent) {
        let from = place(lit, raw, op.span.start);
        let to = place(lit, raw, op.span.end);
        scan.token(pos, from.offset() - pos.offset(), Kind::String, Mods::NONE);
        scan.token(
            from,
            to.offset() - from.offset(),
            Kind::String,
            Mods::FORMAT,
        );
        pos = to;
    }
    let end = lit.pos.offset() + raw.len();
    scan.token(
        pos,
        end.saturating_sub(pos.offset()),
        Kind::String,
        Mods::NONE,
    );
    true
}

/// The tokens of an import: its name, or the name of the package
/// where its path holds it: gopls's `importSpec`.
fn import_spec(scan: &mut Scan<'_>, spec: Id<ImportSpec>) {
    let tree = scan.tree();
    let spec = tree.get(spec);
    let src = scan.file.src();
    if let Some(name) = spec.name {
        let name = tree.get(name);
        let text = name.name(src);
        if text != b"_" && text != b"." {
            scan.token(name.pos, text.len(), Kind::Namespace, Mods::NONE);
        }
        return;
    }
    let raw = tree.get(spec.path).value(src);
    let Ok(path) = unquote_bytes(&raw) else {
        return;
    };
    let path = String::from_utf8_lossy(&path);
    let Some(name) = scan.imports.names.get(path.as_ref()) else {
        return;
    };
    let at = raw
        .windows(name.len().max(1))
        .rposition(|window| window == name.as_bytes());
    let at = if name.is_empty() { Some(raw.len()) } else { at };
    if let Some(at) = at {
        let start = tree.get(spec.path).pos;
        let start = start.plus(u32::try_from(at).unwrap_or(u32::MAX));
        scan.token(start, name.len(), Kind::Namespace, Mods::NONE);
    }
}
