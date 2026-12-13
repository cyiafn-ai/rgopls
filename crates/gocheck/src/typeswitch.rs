//! A type switch: the `TypeSwitchStmt` case of Go's `stmt`, with
//! `caseTypes` and `isNil`.

use gosyntax::ast::{
    AssignStmt, CaseClause, Expr, ExprId, Id, Ident, List, Stmt, StmtId, TypeSwitchStmt, unparen,
};
use gosyntax::token::Token;
use gotypes::{Basic, ObjId, ObjKind, Object, TypeId, VarKind, is_type_param, is_valid};

use crate::ask::{identical, is_interface};
use crate::assert::{Assertion, type_assertion};
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::expr;
use crate::flow::multiple_defaults;
use crate::ident::lookup;
use crate::operand::{Operand, operand_text, type_text};
use crate::report::{error, report, soft_error, span, span_of};
use crate::resolve::ident_text;
use crate::scope::declare;
use crate::stmt::{Ctxt, open_scope, simple_stmt, stmt_list};
use crate::typexpr::var_type;

/// A type or nil of an earlier case, and where it is written.
type SeenType = (Option<TypeId>, ExprId);

/// Checks a type switch in a scope of its own, and each of its
/// clauses in a scope of their own. The name of a guard `v := x.(type)`
/// declares a variable in each clause, of the type of the clause if
/// it has one type and of the type of `x` otherwise; one of them must
/// be used.
pub fn type_switch(check: &mut Checker<'_>, inner: Ctxt, id: Id<TypeSwitchStmt>) {
    let inner = inner.with(Ctxt::BREAK_OK).with(Ctxt::IN_TYPE_SWITCH);
    let s: TypeSwitchStmt = check.tree().get(id);
    let outer = open_scope(check, id.into());
    simple_stmt(check, s.init);
    if let Some((lhs, x)) = guard(check, s.assign) {
        clauses(check, inner, (lhs, x), &s);
    } else {
        let msg = "incorrect form of type switch guard".to_owned();
        error(check, span(check, id), Code::InvalidSyntaxTree, msg);
    }
    check.env.scope = outer;
}

/// The name that a guard declares, if any, and the expression whose
/// type is switched on.
type Guard = (Option<Id<Ident>>, ExprId);

/// The name that the guard `guard` declares, if any, and the
/// expression whose type is switched on, or none for a guard that the
/// parser does not make. The blank name declares nothing: it is `no
/// new variable`.
fn guard(check: &mut Checker<'_>, guard: StmtId) -> Option<Guard> {
    let tree = check.tree();
    let (lhs, rhs) = if let Stmt::Expr(id) = guard.kind() {
        (None, tree.get(id).x)
    } else if let Stmt::Assign(id) = guard.kind() {
        let assign: AssignStmt = tree.get(id);
        let (&[lhs], &[rhs]) = (tree.list(assign.lhs), tree.list(assign.rhs)) else {
            return None;
        };
        let Expr::Ident(lhs) = lhs.kind() else {
            return None;
        };
        if assign.tok != Token::Define {
            return None;
        }
        (Some(lhs), rhs)
    } else {
        return None;
    };
    let Expr::TypeAssert(assert) = rhs.kind() else {
        return None;
    };
    let assert = tree.get(assert);
    if assert.ty.is_some() {
        return None;
    }
    let lhs = lhs.filter(|&lhs| {
        let blank = ident_text(check, lhs) == "_";
        if blank {
            let msg = "no new variable on left side of :=".to_owned();
            soft_error(check, span(check, lhs), Code::NoNewVar, msg);
        } else if let Some(info) = check.found() {
            info.record_def(lhs, None);
        }
        !blank
    });
    Some((lhs, assert.x))
}

/// Checks the clauses of the type switch `s` on the expression `x`,
/// whose guard declares `lhs`.
fn clauses(check: &mut Checker<'_>, inner: Ctxt, (lhs, x): Guard, s: &TypeSwitchStmt) {
    let mut operand = Operand::new();
    expr(check, &mut operand, x);
    let mut sx = None;
    if operand.is_valid() {
        let param = is_type_param(check.store, operand.typ);
        if !param && is_interface(check.store, operand.typ) {
            sx = Some(&operand);
        } else {
            let operand_text = operand_text(check, &operand);
            let msg = if param {
                format!("cannot use type switch on type parameter value {operand_text}")
            } else {
                format!("{operand_text} is not an interface")
            };
            error(
                check,
                span_of(check, &operand),
                Code::InvalidTypeSwitch,
                msg,
            );
        }
    }
    let list = check.tree().list(check.tree().get(s.body).list);
    multiple_defaults(check, list);
    let mut vars: Vec<ObjId> = Vec::new();
    let mut seen: Vec<SeenType> = Vec::new();
    for &c in list {
        let Stmt::Case(clause) = c.kind() else {
            let msg = "incorrect type switch case".to_owned();
            error(check, span(check, c), Code::InvalidSyntaxTree, msg);
            continue;
        };
        let clause: CaseClause = check.tree().get(clause);
        let typ = case_types(check, sx, clause.list, &mut seen);
        let outer = open_scope(check, c);
        if let Some(lhs) = lhs {
            vars.push(clause_var(check, lhs, typ, (c, &clause)));
        }
        stmt_list(check, inner, clause.body);
        check.env.scope = outer;
    }
    let Some(lhs) = lhs else {
        return;
    };
    // The variables of the clauses are one for whether it is used.
    let mut used = false;
    for var in vars {
        used |= !check.used.insert(var);
    }
    if !used {
        let msg = format!("{} declared and not used", ident_text(check, lhs));
        soft_error(check, span(check, lhs), Code::UnusedVar, msg);
    }
}

/// Declares the variable of the guard's name `lhs` in the scope of
/// the clause `c`, with the type `typ`, seen from the colon on, and
/// notes it for the clause.
fn clause_var(
    check: &mut Checker<'_>,
    lhs: Id<Ident>,
    typ: TypeId,
    (c, clause): (StmtId, &CaseClause),
) -> ObjId {
    let name = check.store.names.intern(ident_text(check, lhs));
    let lift = |pos| check.files.lift(check.env.file, pos);
    let pos = lift(check.tree().get(lhs).pos);
    let colon = lift(clause.colon);
    let var = Object::var(VarKind::Local, pos, Some(check.pkg), name).of(Some(typ));
    let var = check.store.objects.push(var);
    declare(check, check.env.scope, None, var, colon);
    if let Some(info) = check.found() {
        info.record_clause_var(c, var);
    }
    var
}

/// Whether `e` is the predeclared nil, also in parentheses: Go's
/// `isNil`.
fn is_nil(check: &Checker<'_>, e: ExprId) -> bool {
    let Expr::Ident(name) = unparen(check.tree(), e).kind() else {
        return false;
    };
    let found = lookup(check, ident_text(check, name));
    let object = found.and_then(|obj| check.store.objects.get(obj));
    object.is_some_and(|object| matches!(object.kind, ObjKind::Nil))
}

/// Checks the types `types` of a clause, reports one that an earlier
/// clause of `seen` has, and one that the value `x` switched on can
/// never have. The answer is the type of the variable of the clause:
/// the one type, or the type of `x`, which is none where the guard is
/// invalid. Go's `caseTypes`.
fn case_types(
    check: &mut Checker<'_>,
    x: Option<&Operand>,
    types: List<ExprId>,
    seen: &mut Vec<SeenType>,
) -> TypeId {
    let types = check.tree().list(types);
    let mut last = None;
    for &e in types {
        if is_nil(check, e) {
            last = None;
            expr(check, &mut Operand::new(), e);
        } else {
            let typ = var_type(check, e);
            last = Some(typ);
            if !is_valid(check.store, typ) {
                continue;
            }
        }
        let mut same = |other: Option<TypeId>| match (last, other) {
            (None, None) => true,
            (Some(typ), Some(other)) => identical(check.store, typ, other),
            (None, Some(_)) | (Some(_), None) => false,
        };
        if let Some(&(_, other)) = seen.iter().find(|(other, _)| same(*other)) {
            let text = last.map_or_else(|| "nil".to_owned(), |typ| type_text(check, typ));
            let parts = [
                (
                    span(check, e),
                    format!("duplicate case {text} in type switch"),
                ),
                (span(check, other), "previous case".to_owned()),
            ];
            report(check, Code::DuplicateCase, false, &parts);
            continue;
        }
        seen.push((last, e));
        if let (Some(x), Some(typ)) = (x, last) {
            type_assertion(check, x, typ, (e, Assertion::Case));
        }
    }
    match last {
        Some(typ) if types.len() == 1 => typ,
        Some(_) | None => x.map_or(Basic::Invalid.id(), |x| x.typ),
    }
}
