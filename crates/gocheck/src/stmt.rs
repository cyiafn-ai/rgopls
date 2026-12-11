//! Statements in the body of a function: Go's `funcBody`, `usage`,
//! `stmtList`, `stmt` for the statements that are built,
//! `suspendedCall` and `isTerminating` of `return.go`.

use goconstant::make_int64;
use gosyntax::ast::{
    AssignStmt, BlockStmt, CallExpr, ExprId, Id, IncDecStmt, List, ReturnStmt, SendStmt, Stmt,
    StmtId, unparen,
};
use gosyntax::token::Token;
use gotypes::{
    Basic, Info, Name, ObjId, ObjKind, Type, TypeId, VarKind, all_basic, new_scope, object_string,
};

use crate::assign::assignment;
use crate::assignments::{assign_var, assign_vars, init_vars, short_var_decl};
use crate::binary::{Operation, operate};
use crate::built::{Built, Straight, Unchecked, kind, straight};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::process_delayed;
use crate::expr::{ExprKind, INVALID_OP, expr, raw_expr};
use crate::ident::lookup;
use crate::local::decl_stmt;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{at, at_obj, error, report, soft_error, span, span_of, within};
use crate::unary::chan_elem;

/// Checks the body `body` of a function of the signature `sig`:
/// Go's `funcBody`.
///
/// The statements see the parameters and results, and a reference
/// to the package scope counts for the declaration `decl`. In a
/// constant declaration `iota` stays what it is there. A function
/// with results must end in a statement that ends it, and every
/// local variable must be used.
pub fn func_body(
    check: &mut Checker<'_>,
    body: Id<BlockStmt>,
    sig: TypeId,
    (decl, iota): (Option<usize>, Option<i64>),
) {
    let Type::Signature(at_sig) = check.store.types.get(sig) else {
        return;
    };
    let sig = check.store.types.signature(at_sig);
    check.env.decl = decl;
    check.env.iota = iota.map(make_int64);
    check.env.scope = sig.scope.unwrap_or(check.env.scope);
    check.env.results = sig
        .results
        .filter(|&results| !check.store.types.vars(Some(results)).is_empty());
    let block: BlockStmt = check.tree().get(body);
    stmt_list(check, block.list);
    if check.env.results.is_some() && !is_terminating_list(check, block.list) {
        let msg = "missing return".to_owned();
        error(check, at(check, block.rbrace), Code::MissingReturn, msg);
    }
    if let Some(scope) = sig.scope {
        usage(check, scope);
    }
}

/// Reports the local variables of `scope` and of the blocks inside
/// it that nothing uses, each scope in the order of the source: Go's
/// `usage`. The scope of a function inside is its own body's.
fn usage(check: &mut Checker<'_>, scope: gotypes::ScopeId) {
    let mut unused: Vec<ObjId> = check
        .store
        .scopes
        .objects(scope)
        .filter(|&obj| {
            let local = check.store.objects.get(obj).is_some_and(|object| {
                matches!(
                    object.kind,
                    ObjKind::Var {
                        kind: VarKind::Local,
                        ..
                    }
                )
            });
            local && !check.used.contains(&obj)
        })
        .collect();
    let pos = |obj| check.store.objects.get(obj).map(|object| object.pos);
    unused.sort_by_key(|&obj| pos(obj));
    for var in unused {
        let msg = format!("declared and not used: {}", check.name_of(var));
        soft_error(check, at_obj(check, var), Code::UnusedVar, msg);
    }
    let children: Vec<_> = check.store.scopes.children(scope).collect();
    for child in children {
        let func = check
            .store
            .scopes
            .get(child)
            .is_some_and(gotypes::Scope::is_func);
        if !func {
            usage(check, child);
        }
    }
}

/// Checks the statements `list`: Go's `stmtList`.
fn stmt_list(check: &mut Checker<'_>, list: List<StmtId>) {
    for &s in check.tree().list(list) {
        stmt(check, s);
    }
}

/// Checks the statement `s`, and then what it put off: Go's `stmt`.
fn stmt(check: &mut Checker<'_>, s: StmtId) {
    let top = check.delayed.len();
    let tree = check.tree();
    match straight(s) {
        Straight::Nothing => {}
        Straight::Decl(decl) => decl_stmt(check, tree.get(decl).decl),
        Straight::Expr(id) => expr_stmt(check, tree.get(id).x),
        Straight::Send(id) => send(check, id),
        Straight::IncDec(id) => inc_dec(check, id),
        Straight::Assign(id) => assign_stmt(check, id),
        Straight::Go(id) => suspended_call(check, "go", tree.get(id).call),
        Straight::Defer(id) => suspended_call(check, "defer", tree.get(id).call),
        Straight::Return(id) => return_stmt(check, id),
        Straight::Block(id) => block(check, id),
        Straight::Other => check.decline(Unchecked::Syntax),
    }
    process_delayed(check, top);
}

/// Checks the block `id` in a scope of its own: Go's `openScope`.
fn block(check: &mut Checker<'_>, id: Id<BlockStmt>) {
    let tree = check.tree();
    let outer = check.env.scope;
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(id)), lift(tree.end(id))];
    let scope = new_scope(check.store, Some(outer), extent);
    if let Some(info) = check.found() {
        info.record_block_scope(tree, id, scope);
    }
    check.env.scope = scope;
    stmt_list(check, tree.get(id).list);
    check.env.scope = outer;
}

/// Checks an expression that stands as a statement: only a call or a
/// receive may.
fn expr_stmt(check: &mut Checker<'_>, e: ExprId) {
    let mut x = Operand::new();
    let what = raw_expr(check, &mut x, e);
    let (code, msg) = if x.mode == Mode::Builtin {
        (Code::UncalledBuiltin, "must be called")
    } else if x.mode == Mode::TypeExpr {
        (Code::NotAnExpr, "is not an expression")
    } else if what == ExprKind::Statement {
        return;
    } else {
        (Code::UnusedExpr, "is not used")
    };
    let msg = format!("{} {msg}", operand_text(check, &x));
    error(check, span_of(check, &x), code, msg);
}

/// Checks the call of a `go` or `defer` statement, whose `keyword`
/// that is: Go's `suspendedCall`. A conversion and a call whose
/// value must be used are errors.
fn suspended_call(check: &mut Checker<'_>, keyword: &str, call: Id<CallExpr>) {
    let mut x = Operand::new();
    let (code, msg) = match raw_expr(check, &mut x, call.into()) {
        ExprKind::Statement => return,
        ExprKind::Conversion if keyword == "go" => {
            (Code::InvalidGo, "requires function call, not conversion")
        }
        ExprKind::Conversion => (Code::InvalidDefer, "requires function call, not conversion"),
        ExprKind::Expression => (Code::UnusedResults, "discards result of"),
    };
    let msg = format!("{keyword} {msg} {}", operand_text(check, &x));
    error(check, span_of(check, &x), code, msg);
}

/// Checks `ch <- v`.
fn send(check: &mut Checker<'_>, id: Id<SendStmt>) {
    let s: SendStmt = check.tree().get(id);
    let (mut ch, mut val) = (Operand::new(), Operand::new());
    expr(check, &mut ch, s.chan);
    expr(check, &mut val, s.value);
    if !ch.is_valid() || !val.is_valid() {
        return;
    }
    let place = within(check, id, s.arrow);
    if let Some(elem) = chan_elem(check, place, &ch, false) {
        assignment(check, &mut val, Some(elem), "send");
    }
}

/// Checks `x++` and `x--`: `x += 1` and `x -= 1` of a number.
fn inc_dec(check: &mut Checker<'_>, id: Id<IncDecStmt>) {
    let s: IncDecStmt = check.tree().get(id);
    let op = if s.tok == Token::Inc {
        Token::Add
    } else {
        Token::Sub
    };
    let mut x = Operand::new();
    expr(check, &mut x, s.x);
    if !x.is_valid() {
        return;
    }
    if !all_basic(check.store, x.typ, Info::NUMERIC) {
        let msg = format!(
            "{INVALID_OP}{}{} (non-numeric type {})",
            expr_text(check, Some(s.x)),
            s.tok.as_str(),
            type_text(check, x.typ)
        );
        error(check, span(check, s.x), Code::NonNumericIncDec, msg);
        return;
    }
    expr(check, &mut x, s.x);
    let mut one = Operand::new();
    one.mode = Mode::Constant;
    one.typ = Basic::UntypedInt.id();
    one.val = make_int64(1);
    let operation = Operation {
        e: None,
        op,
        op_pos: s.tok_pos,
        lhs: s.x,
        rhs: None,
    };
    operate(check, &mut x, &mut one, operation);
    if x.is_valid() {
        assign_var(check, s.x, (None, Some(&mut x)), "assignment");
    }
}

/// The operators of assignments such as `+=`, each with the operator
/// it applies.
const ASSIGN_OPS: [(Token, Token); 11] = [
    (Token::AddAssign, Token::Add),
    (Token::SubAssign, Token::Sub),
    (Token::MulAssign, Token::Mul),
    (Token::QuoAssign, Token::Quo),
    (Token::RemAssign, Token::Rem),
    (Token::AndAssign, Token::And),
    (Token::OrAssign, Token::Or),
    (Token::XorAssign, Token::Xor),
    (Token::ShlAssign, Token::Shl),
    (Token::ShrAssign, Token::Shr),
    (Token::AndNotAssign, Token::AndNot),
];

/// The operator of an assignment such as `+=`: Go's `assignOp`.
fn assign_op(tok: Token) -> Option<Token> {
    ASSIGN_OPS
        .iter()
        .find(|&&(assign, _)| assign == tok)
        .map(|&(_, op)| op)
}

/// Checks an assignment, a short variable declaration or an
/// assignment with an operator.
fn assign_stmt(check: &mut Checker<'_>, id: Id<AssignStmt>) {
    let s: AssignStmt = check.tree().get(id);
    let (lhs, rhs) = (check.tree().list(s.lhs), check.tree().list(s.rhs));
    if matches!(s.tok, Token::Assign | Token::Define) {
        if lhs.is_empty() {
            let msg = "missing lhs in assignment".to_owned();
            error(check, span(check, id), Code::InvalidSyntaxTree, msg);
        } else if s.tok == Token::Define {
            short_var_decl(check, within(check, id, s.tok_pos), lhs, rhs);
        } else {
            assign_vars(check, lhs, rhs);
        }
        return;
    }
    let (&[target], &[value]) = (lhs, rhs) else {
        let msg = format!(
            "assignment operation {} requires single-valued expressions",
            s.tok.as_str()
        );
        error(
            check,
            within(check, id, s.tok_pos),
            Code::MultiValAssignOp,
            msg,
        );
        return;
    };
    let Some(op) = assign_op(s.tok) else {
        let msg = format!("unknown assignment operation {}", s.tok.as_str());
        error(check, at(check, s.tok_pos), Code::InvalidSyntaxTree, msg);
        return;
    };
    let (mut x, mut y) = (Operand::new(), Operand::new());
    expr(check, &mut x, target);
    expr(check, &mut y, value);
    let operation = Operation {
        e: None,
        op,
        op_pos: s.tok_pos,
        lhs: target,
        rhs: Some(value),
    };
    operate(check, &mut x, &mut y, operation);
    if x.is_valid() {
        assign_var(check, target, (None, Some(&mut x)), "assignment");
    }
}

/// Checks a return statement against the results of the function.
/// Without values, a function with named results returns them, and
/// none of their names may stand for something else there: Go
/// writes the result where it names the other declaration.
fn return_stmt(check: &mut Checker<'_>, id: Id<ReturnStmt>) {
    let s: ReturnStmt = check.tree().get(id);
    let vars = check.store.types.vars(check.env.results).to_vec();
    let named = vars
        .first()
        .and_then(|&var| check.store.objects.get(var))
        .is_some_and(|var| var.name != Name::EMPTY);
    if !s.results.is_empty() || !named {
        let values = check.tree().list(s.results);
        init_vars(check, &vars, values, Some(span(check, id)));
        return;
    }
    for var in vars {
        let name = check.name_of(var);
        let Some(alt) = lookup(check, name).filter(|&alt| alt != var) else {
            continue;
        };
        let parts = [
            (
                span(check, id),
                format!("result parameter {name} not in scope at return"),
            ),
            (
                at_obj(check, alt),
                format!(
                    "inner declaration of {}",
                    object_string(check.store, var, check.qualifier())
                ),
            ),
        ];
        report(check, Code::OutOfScopeResult, false, &parts);
    }
}

/// Whether the statements `list` end the function: the last one that
/// is not empty does. Go's `isTerminatingList`.
fn is_terminating_list(check: &Checker<'_>, list: List<StmtId>) -> bool {
    let list = check.tree().list(list);
    let ending = list
        .iter()
        .rev()
        .find(|s| !matches!(s.kind(), Stmt::Empty(_)));
    ending.is_some_and(|&s| is_terminating(check, s))
}

/// Whether the statement `s` ends the function: a return statement,
/// a call of `panic` and a block that ends in one. Go's
/// `isTerminating` for the statements that are built.
fn is_terminating(check: &Checker<'_>, s: StmtId) -> bool {
    let tree = check.tree();
    match straight(s) {
        Straight::Return(_) => true,
        Straight::Expr(id) => {
            let x = unparen(tree, tree.get(id).x);
            matches!(kind(x), Built::Call(_)) && check.panics.contains(&(check.env.file, x))
        }
        Straight::Block(id) => is_terminating_list(check, tree.get(id).list),
        Straight::Nothing
        | Straight::Decl(_)
        | Straight::Send(_)
        | Straight::IncDec(_)
        | Straight::Assign(_)
        | Straight::Go(_)
        | Straight::Defer(_)
        | Straight::Other => false,
    }
}
