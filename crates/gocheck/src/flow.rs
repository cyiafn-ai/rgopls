//! The statements of control flow in a body: the `if`, expression
//! `switch`, `for` and branch cases of Go's `stmt`, with
//! `multipleDefaults` and `caseValues`.

use goconstant::{Kind, Value, float64_val, int64_val, make_bool, string_val, uint64_val};
use gosyntax::ast::{
    AssignStmt, BranchStmt, CaseClause, ExprId, ForStmt, Id, IfStmt, List, Pos, Stmt, StmtId,
    SwitchStmt,
};
use gosyntax::token::Token;
use gotypes::{Basic, Info, TypeId, all_basic, comparable, has_nil, identical};

use crate::assign::assignment;
use crate::checker::Checker;
use crate::code::Code;
use crate::comparison::case_comparison;
use crate::expr::expr;
use crate::ident::use_expr;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{Span, error, report, soft_error, span, span_of};
use crate::stmt::{Ctxt, open_scope, simple_stmt, stmt, stmt_list};
use crate::untyped::convert_untyped;

/// Checks the condition `cond` of an `if` or a `for`, the statement
/// that `what` names: it must be a boolean.
fn condition(check: &mut Checker<'_>, cond: ExprId, what: &str) {
    let mut x = Operand::new();
    expr(check, &mut x, cond);
    if x.is_valid() && !all_basic(check.store, x.typ, Info::BOOLEAN) {
        let msg = format!("non-boolean condition in {what} statement");
        error(check, span(check, cond), Code::InvalidCond, msg);
    }
}

/// Checks an `if` statement in a scope of its own.
pub fn if_stmt(check: &mut Checker<'_>, inner: Ctxt, id: Id<IfStmt>) {
    let s: IfStmt = check.tree().get(id);
    let outer = open_scope(check, id.into());
    simple_stmt(check, s.init);
    condition(check, s.cond, "if");
    stmt(check, inner, s.body.into());
    if let Some(els) = s.els {
        match els.kind() {
            Stmt::If(_) | Stmt::Block(_) => stmt(check, inner, els),
            Stmt::Bad(_) => {}
            Stmt::Decl(_)
            | Stmt::Empty(_)
            | Stmt::Labeled(_)
            | Stmt::Expr(_)
            | Stmt::Send(_)
            | Stmt::IncDec(_)
            | Stmt::Assign(_)
            | Stmt::Go(_)
            | Stmt::Defer(_)
            | Stmt::Return(_)
            | Stmt::Branch(_)
            | Stmt::Case(_)
            | Stmt::Switch(_)
            | Stmt::TypeSwitch(_)
            | Stmt::Comm(_)
            | Stmt::Select(_)
            | Stmt::For(_)
            | Stmt::Range(_) => {
                let msg = "invalid else branch in if statement".to_owned();
                error(check, span(check, els), Code::InvalidSyntaxTree, msg);
            }
        }
    }
    check.env.scope = outer;
}

/// Checks a `for` statement without `range` in a scope of its own.
/// The post statement may not declare.
pub fn for_stmt(check: &mut Checker<'_>, inner: Ctxt, id: Id<ForStmt>) {
    let inner = inner.with(Ctxt::BREAK_OK).with(Ctxt::CONTINUE_OK);
    let s: ForStmt = check.tree().get(id);
    let outer = open_scope(check, id.into());
    simple_stmt(check, s.init);
    if let Some(cond) = s.cond {
        condition(check, cond, "for");
    }
    simple_stmt(check, s.post);
    if let Some(post) = s.post
        && let Stmt::Assign(assign) = post.kind()
    {
        let assign: AssignStmt = check.tree().get(assign);
        if assign.tok == Token::Define {
            let msg = "cannot declare in post statement".to_owned();
            soft_error(check, span(check, post), Code::InvalidPostDecl, msg);
            for &lhs in check.tree().list(assign.lhs) {
                use_expr(check, lhs, false);
            }
        }
    }
    stmt(check, inner, s.body.into());
    check.env.scope = outer;
}

/// Checks `break`, `continue` or `fallthrough` without a label where
/// the context `ctxt` allows it. A branch with a label waits for
/// `labels`.
pub fn branch(check: &mut Checker<'_>, ctxt: Ctxt, id: Id<BranchStmt>) {
    let s: BranchStmt = check.tree().get(id);
    if s.label.is_some() {
        // `labels` checks it once the body is done.
        check.has_label = true;
        return;
    }
    // The parser makes a branch statement only of the four branch
    // tokens, and only `goto` has always a label.
    let (code, msg) = if s.tok == Token::Break {
        if ctxt.has(Ctxt::BREAK_OK) {
            return;
        }
        (
            Code::MisplacedBreak,
            "break not in for, switch, or select statement",
        )
    } else if s.tok == Token::Continue {
        if ctxt.has(Ctxt::CONTINUE_OK) {
            return;
        }
        (Code::MisplacedContinue, "continue not in for statement")
    } else if s.tok == Token::Fallthrough && !ctxt.has(Ctxt::FALLTHROUGH_OK) {
        let msg = if ctxt.has(Ctxt::FINAL_SWITCH_CASE) {
            "cannot fallthrough final case in switch"
        } else if ctxt.has(Ctxt::IN_TYPE_SWITCH) {
            "cannot fallthrough in type switch"
        } else {
            "fallthrough statement out of place"
        };
        (Code::MisplacedFallthrough, msg)
    } else {
        return;
    };
    error(check, span(check, id), code, msg.to_owned());
}

/// Checks an expression switch in a scope of its own, and each of its
/// clauses in a scope of their own. A switch without an expression
/// switches on the constant `true`.
pub fn switch_stmt(check: &mut Checker<'_>, inner: Ctxt, id: Id<SwitchStmt>) {
    let inner = inner.with(Ctxt::BREAK_OK);
    let s: SwitchStmt = check.tree().get(id);
    let outer = open_scope(check, id.into());
    simple_stmt(check, s.init);
    let mut x = Operand::new();
    let tag = if let Some(tag) = s.tag {
        switch_tag(check, &mut x, tag);
        expr_text(check, Some(tag))
    } else {
        x.mode = Mode::Constant;
        x.typ = Basic::Bool.id();
        x.val = make_bool(true);
        "true".to_owned()
    };
    let clauses = check.tree().list(check.tree().get(s.body).list);
    multiple_defaults(check, clauses);
    let mut seen = Vec::new();
    for (at, &c) in clauses.iter().enumerate() {
        let Stmt::Case(clause) = c.kind() else {
            let msg = "incorrect expression switch case".to_owned();
            error(check, span(check, c), Code::InvalidSyntaxTree, msg);
            continue;
        };
        let clause: CaseClause = check.tree().get(clause);
        case_values(check, (&x, &tag), clause.list, &mut seen);
        let outer = open_scope(check, c);
        let ctxt = if at + 1 < clauses.len() {
            inner.with(Ctxt::FALLTHROUGH_OK)
        } else {
            inner.with(Ctxt::FINAL_SWITCH_CASE)
        };
        stmt_list(check, ctxt, clause.body);
        check.env.scope = outer;
    }
    check.env.scope = outer;
}

/// Checks the expression `tag` of a switch into `x`, as a value
/// assigned to an unseen variable: it must be comparable.
fn switch_tag(check: &mut Checker<'_>, x: &mut Operand, tag: ExprId) {
    expr(check, x, tag);
    assignment(check, x, None, "switch expression");
    if x.is_valid() && !comparable(check.store, x.typ) && !has_nil(check.store, x.typ) {
        let msg = format!(
            "cannot switch on {} ({} is not comparable)",
            operand_text(check, x),
            type_text(check, x.typ)
        );
        error(check, span_of(check, x), Code::InvalidExprSwitch, msg);
        x.invalidate();
    }
}

/// Reports every default clause of `clauses` after the first: Go's
/// `multipleDefaults`.
fn multiple_defaults(check: &mut Checker<'_>, clauses: &[StmtId]) {
    let mut first: Option<Pos> = None;
    for &c in clauses {
        let Stmt::Case(clause) = c.kind() else {
            let msg = "case/communication clause expected".to_owned();
            error(check, span(check, c), Code::InvalidSyntaxTree, msg);
            continue;
        };
        if !check.tree().get(clause).list.is_empty() {
            continue;
        }
        let Some(first) = first else {
            first = Some(check.tree().pos(c));
            continue;
        };
        let place = check.files.lift(check.env.file, first);
        let msg = format!(
            "multiple defaults (first at {})",
            check.files.position(place)
        );
        error(check, span(check, c), Code::DuplicateDefault, msg);
    }
}

/// A constant value of a case, as Go's `goVal` makes it to find two
/// that are the same: an integer, an exact float or a string.
#[derive(Debug, PartialEq)]
enum Seen {
    /// An integer that fits an `int64`.
    Int(i64),
    /// An integer that fits a `uint64` alone.
    Uint(u64),
    /// A float that a `float64` holds exactly.
    Float(f64),
    /// A string.
    Str(Vec<u8>),
}

/// A constant of a case that duplicates are looked for: its value,
/// type and place.
type Case = (Seen, TypeId, Span);

/// The value `val` of a case as Go's `goVal` gives it, or none for
/// one that duplicates are not looked for.
fn go_val(val: &Value) -> Option<Seen> {
    match val.kind() {
        Kind::Int => match (int64_val(val).ok()?, uint64_val(val).ok()?) {
            ((small, true), _) => Some(Seen::Int(small)),
            (_, (large, true)) => Some(Seen::Uint(large)),
            _ => None,
        },
        Kind::Float => match float64_val(val).ok()? {
            (float, true) => Some(Seen::Float(float)),
            (_, false) => None,
        },
        Kind::String => Some(Seen::Str(string_val(val).ok()?.to_vec())),
        Kind::Unknown | Kind::Bool | Kind::Complex => None,
    }
}

/// Checks the values `values` of a case against the switch value
/// `x`, whose expression reads `tag`, and reports a constant that an
/// earlier case of `seen` has with an identical type: Go's
/// `caseValues`.
fn case_values(
    check: &mut Checker<'_>,
    (x, tag): (&Operand, &str),
    values: List<ExprId>,
    seen: &mut Vec<Case>,
) {
    for &e in check.tree().list(values) {
        let mut v = Operand::new();
        expr(check, &mut v, e);
        if !x.is_valid() || !v.is_valid() {
            continue;
        }
        convert_untyped(check, &mut v, x.typ);
        if !v.is_valid() {
            continue;
        }
        let mut res = v.clone();
        case_comparison(check, &mut res, x, tag);
        if !res.is_valid() || v.mode != Mode::Constant {
            continue;
        }
        let Some(val) = go_val(&v.val) else {
            continue;
        };
        let place = span_of(check, &v);
        let earlier = seen
            .iter()
            .find(|(other, typ, _)| *other == val && identical(check.store, v.typ, *typ));
        if let Some(&(_, _, previous)) = earlier {
            let parts = [
                (
                    place,
                    format!(
                        "duplicate case {} in expression switch",
                        operand_text(check, &v)
                    ),
                ),
                (at_start(previous), "previous case".to_owned()),
            ];
            report(check, Code::DuplicateCase, false, &parts);
            continue;
        }
        seen.push((val, v.typ, place));
    }
}

/// The start of `span` alone, as Go's `atPos` points at it.
const fn at_start(span: Span) -> Span {
    Span::at(span.start)
}
