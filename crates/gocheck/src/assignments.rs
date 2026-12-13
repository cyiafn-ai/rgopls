//! Assignments of several values and assignments as statements:
//! Go's `initVars`, `lhsVar`, `assignVar`, `assignVars`,
//! `shortVarDecl`, `assignError` and `returnError` of
//! `assignments.go`.

use std::collections::HashSet;

use gosyntax::ast::{ExprId, Pos, unparen};
use gotypes::{Basic, BuildMix, ObjId, ObjKind, Object, TypeId, VarKind, is_type_param, is_valid};

use crate::arguments::{Last, expr_list, multi_expr, types_summary};
use crate::ask::under;
use crate::assign::{aim_at, assignment, init_var};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
use crate::delayed::process_delayed;
use crate::expr::{Aim, Desc, expr, expr_to};
use crate::ident::{unused_local, use_expr};
use crate::operand::{Mode, Operand, StandIn, expr_text};
use crate::report::{Span, error, report, soft_error, span, span_of};
use crate::resolve::{ident_text, new_var};
use crate::scope::declare;

/// A count with its unit, as Go's `measure` writes it.
fn measure(count: usize, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural}")
}

/// Whether the expression `e` is a call, also in parentheses.
fn is_call(check: &Checker<'_>, e: ExprId) -> bool {
    matches!(kind(unparen(check.tree(), e)), Built::Call(_))
}

/// Reports that `l` variables get `r` values, which `rhs` are: Go's
/// `assignError`.
fn assign_error(check: &mut Checker<'_>, rhs: &[ExprId], l: usize, r: usize) {
    let Some(&first) = rhs.first() else {
        return;
    };
    let (names, got) = (measure(l, "variable"), measure(r, "value"));
    let msg = if let (Built::Call(call), 1) = (kind(unparen(check.tree(), first)), rhs.len()) {
        let fun = expr_text(check, Some(check.tree().get(call).fun));
        format!("assignment mismatch: {names} but {fun} returns {got}")
    } else {
        format!("assignment mismatch: {names} but {got}")
    };
    error(check, span(check, first), Code::WrongAssignCount, msg);
}

/// Reports that the values `rhs` of the return statement at `at` are
/// not the results `lhs`: Go's `returnError`.
fn return_error(check: &mut Checker<'_>, at: Span, lhs: &[ObjId], rhs: &[Operand]) {
    let (l, r) = (lhs.len(), rhs.len());
    let (at, which) = match (rhs.get(l), r.checked_sub(1).and_then(|last| rhs.get(last))) {
        (Some(extra), _) => (span_of(check, extra), "too many"),
        (None, Some(last)) => (span_of(check, last), "not enough"),
        (None, None) => (at, "not enough"),
    };
    let have: Vec<TypeId> = rhs.iter().map(|x| x.typ).collect();
    let invalid = Basic::Invalid.id();
    let want: Vec<TypeId> = lhs
        .iter()
        .map(|&var| type_of(check, var).unwrap_or(invalid))
        .collect();
    let parts = [
        (at, format!("{which} return values")),
        (
            Span::at(Pos::NONE),
            format!("have {}", types_summary(check, &have, Last::Plain)),
        ),
        (
            Span::at(Pos::NONE),
            format!("want {}", types_summary(check, &want, Last::Plain)),
        ),
    ];
    report(check, Code::WrongResultCount, false, &parts);
}

/// Whether the two values of `values` are a value and the one that
/// says whether it is there, both valid: then Go records the pair.
fn comma_ok_pair(values: &[Operand]) -> Option<[TypeId; 2]> {
    let [x, ok] = values else {
        return None;
    };
    let pair = ok
        .stand_in
        .is_some_and(|(stand_in, _)| stand_in == StandIn::OkValue);
    (pair && x.is_valid() && ok.is_valid()).then_some([x.typ, ok.typ])
}

/// Gives the variables that have no type the invalid one.
fn invalid_types(check: &mut Checker<'_>, lhs: &[ObjId]) {
    for &var in lhs {
        if type_of(check, var).is_none() {
            set_type(check, var, Basic::Invalid.id());
        }
    }
}

/// The function type that the value of the variable `var`, a result
/// in a `return` if `ret`, may be inferred from: what Go's
/// `initVars` hands `expr` as the target.
fn var_target(check: &mut Checker<'_>, var: ObjId, ret: bool) -> Option<Aim<'static>> {
    let typ = type_of(check, var)?;
    aim_at(check, typ, Desc::Var { var, ret })
}

/// Gives the variables `lhs` the values `rhs`: Go's `initVars`. A
/// return statement at `ret` gives the results their values and
/// reports a count that differs in its own words.
///
/// As many values as variables are assigned one by one. Of one value
/// for several variables, a call gives its results and a map index,
/// a receive or an assertion the value that says whether it is
/// there. Anything else is a count that differs, and the variables
/// that have no type then get the invalid one.
pub fn init_vars(check: &mut Checker<'_>, lhs: &[ObjId], rhs: &[ExprId], ret: Option<Span>) {
    let (l, r) = (lhs.len(), rhs.len());
    let context = match ret {
        Some(_) => "return statement",
        None if l > 1 => "multiple assignment",
        None => "assignment",
    };
    let call = matches!(rhs, &[only] if is_call(check, only));
    if l == r && !call {
        for (&var, &value) in lhs.iter().zip(rhs) {
            let target = var_target(check, var, ret.is_some());
            let mut x = Operand::new();
            expr_to(check, target.as_ref(), &mut x, value);
            init_var(check, var, &mut x, context);
        }
        return;
    }
    let &[only] = rhs else {
        if use_all(check, rhs) {
            if let Some(at) = ret {
                let values = expr_list(check, rhs);
                return_error(check, at, lhs, &values);
            } else {
                assign_error(check, rhs, l, r);
            }
        }
        invalid_types(check, lhs);
        return;
    };
    init_shared(check, lhs, only, (context, ret));
}

/// Gives the variables `lhs` the values of the one expression
/// `only`: the end of Go's `initVars`.
fn init_shared(
    check: &mut Checker<'_>,
    lhs: &[ObjId],
    only: ExprId,
    (context, ret): (&str, Option<Span>),
) {
    let l = lhs.len();
    let mut values = multi_expr(check, only, l == 2 && ret.is_none());
    if values.len() == l {
        for (&var, x) in lhs.iter().zip(&mut values) {
            init_var(check, var, x, context);
        }
        if let Some(types) = comma_ok_pair(&values) {
            record_comma_ok(check, only, types);
        }
        return;
    }
    if values.first().is_some_and(Operand::is_valid) {
        if let Some(at) = ret {
            return_error(check, at, lhs, &values);
        } else {
            assign_error(check, &[only], l, values.len());
        }
    }
    invalid_types(check, lhs);
}

/// Notes the values `rhs` and answers whether all are valid: Go's
/// `use`.
fn use_all(check: &mut Checker<'_>, rhs: &[ExprId]) -> bool {
    let mut valid = true;
    for &value in rhs {
        valid &= use_expr(check, value, false);
    }
    valid
}

/// Records that the expression `e`, and what it has in parentheses,
/// gives a value of the first of `types` and one of the second that
/// says whether the first is there: Go's `recordCommaOkTypes`.
fn record_comma_ok(check: &mut Checker<'_>, mut e: ExprId, types: [TypeId; 2]) {
    let pos = span(check, e).pos;
    let empty = check.store.names.intern("");
    let vars = types.map(|typ| {
        let mut var = Object::var(VarKind::Local, pos, Some(check.pkg), empty);
        var.typ = Some(typ);
        check.store.objects.push(var)
    });
    let Some(tuple) = check.store.types.tuple(&vars) else {
        return;
    };
    loop {
        if let Some(info) = check.found() {
            info.retype(e, tuple);
        }
        let Built::Paren(paren) = kind(e) else {
            break;
        };
        e = check.tree().get(paren).x;
    }
}

/// The type of what the left side `lhs` of an assignment stands for:
/// Go's `lhsVar`. None is the blank identifier, which takes any
/// value, and the invalid type is an error. Being assigned is no use
/// of a variable.
fn lhs_var(check: &mut Checker<'_>, lhs: ExprId) -> Option<TypeId> {
    let invalid = Basic::Invalid.id();
    let ident = if let Built::Ident(id) = kind(unparen(check.tree(), lhs)) {
        Some(id)
    } else {
        None
    };
    let name = ident.map(|id| ident_text(check, id));
    if let (Some(id), Some("_")) = (ident, name) {
        if let Some(info) = check.found() {
            info.record_def(id, None);
        }
        return None;
    }
    let unused = name.and_then(|name| unused_local(check, name));
    let mut x = Operand::new();
    expr(check, &mut x, lhs);
    if let Some(var) = unused {
        check.used.remove(&var);
    }
    if !x.is_valid() || !is_valid(check.store, x.typ) {
        return Some(invalid);
    }
    if matches!(x.mode, Mode::Variable | Mode::MapIndex) {
        return Some(x.typ);
    }
    if let Some(Built::Selector(sel)) = x.expr.map(kind) {
        let mut op = Operand::new();
        expr(check, &mut op, check.tree().get(sel).x);
        if op.mode == Mode::MapIndex {
            let msg = format!(
                "cannot assign to struct field {} in map",
                expr_text(check, x.expr)
            );
            error(
                check,
                span_of(check, &x),
                Code::UnaddressableFieldAssign,
                msg,
            );
            return Some(invalid);
        }
    }
    let msg = format!(
        "cannot assign to {} (neither addressable nor a map index expression)",
        expr_text(check, x.expr)
    );
    error(check, span_of(check, &x), Code::UnassignableOperand, msg);
    Some(invalid)
}

/// Assigns to the left side `lhs` the operand `x`, or the value `rhs`
/// where there is no operand: Go's `assignVar`.
pub fn assign_var(
    check: &mut Checker<'_>,
    lhs: ExprId,
    (rhs, x): (Option<ExprId>, Option<&mut Operand>),
    context: &str,
) {
    let target = lhs_var(check, lhs);
    if target.is_some_and(|typ| !is_valid(check.store, typ)) {
        match (x, rhs) {
            (Some(x), _) => x.invalidate(),
            (None, Some(rhs)) => {
                use_expr(check, rhs, false);
            }
            (None, None) => {}
        }
        return;
    }
    let mut own = Operand::new();
    if x.is_none() {
        // Go infers from the type of the left side only where a
        // function type is under it, and a type parameter has an
        // interface under it.
        let to = target.and_then(|typ| {
            if is_type_param(check.store, typ) {
                under(check.store, typ);
                return None;
            }
            aim_at(check, typ, Desc::Expr(lhs))
        });
        if let Some(rhs) = rhs {
            expr_to(check, to.as_ref(), &mut own, rhs);
        }
    }
    let x = x.unwrap_or(&mut own);
    let context = if target.is_none() && context == "assignment" {
        "assignment to _ identifier"
    } else {
        context
    };
    assignment(check, x, target, context);
}

/// Notes the left sides `lhs` of an assignment without using their
/// variables, and answers whether all are valid: Go's `useLHS`.
fn use_lhs(check: &mut Checker<'_>, lhs: &[ExprId]) -> bool {
    let mut valid = true;
    for &e in lhs {
        valid &= use_expr(check, e, true);
    }
    valid
}

/// Checks the assignment of the values `rhs` to `lhs`: Go's
/// `assignVars`.
pub fn assign_vars(check: &mut Checker<'_>, lhs: &[ExprId], rhs: &[ExprId]) {
    let (l, r) = (lhs.len(), rhs.len());
    let context = if l > 1 {
        "multiple assignment"
    } else {
        "assignment"
    };
    let call = matches!(rhs, &[only] if is_call(check, only));
    if l == r && !call {
        for (&to, &value) in lhs.iter().zip(rhs) {
            assign_var(check, to, (Some(value), None), context);
        }
        return;
    }
    let &[only] = rhs else {
        let valid_lhs = use_lhs(check, lhs);
        if use_all(check, rhs) && valid_lhs {
            assign_error(check, rhs, l, r);
        }
        return;
    };
    let mut values = multi_expr(check, only, l == 2);
    if values.len() == l {
        for (&to, x) in lhs.iter().zip(&mut values) {
            assign_var(check, to, (None, Some(x)), context);
        }
        if let Some(types) = comma_ok_pair(&values) {
            record_comma_ok(check, only, types);
        }
        return;
    }
    if values.first().is_some_and(Operand::is_valid) {
        assign_error(check, rhs, l, values.len());
    }
    use_lhs(check, lhs);
}

/// What a short variable declaration found on its left side so far.
struct Short<'a> {
    /// The names on the left, but `_`.
    seen: HashSet<&'a str, BuildMix>,
    /// The variables that the names are, or none for what is no
    /// variable.
    vars: Vec<Option<ObjId>>,
    /// The variables that the declaration declares.
    new_vars: Vec<ObjId>,
    /// Whether something on the left is an error.
    failed: bool,
}

/// Checks the short variable declaration `lhs := rhs`, whose `:=`
/// is at `at`: Go's `shortVarDecl`.
///
/// A name that the block declares already is assigned to, and must
/// be a variable; the others are new variables, which the block
/// declares once the values are checked. Something that is no name
/// and a name twice are errors, and so is a declaration without a
/// new variable.
pub fn short_var_decl(check: &mut Checker<'_>, at: Span, lhs: &[ExprId], rhs: &[ExprId]) {
    let top = check.delayed.len();
    let scope = check.env.scope;
    let mut short = Short {
        seen: HashSet::with_capacity_and_hasher(lhs.len(), BuildMix::default()),
        vars: Vec::with_capacity(lhs.len()),
        new_vars: Vec::with_capacity(lhs.len()),
        failed: false,
    };
    for &e in lhs {
        let var = short_lhs(check, &mut short, e);
        short.failed |= var.is_none();
        short.vars.push(var);
    }
    let blank = check.store.names.intern("_");
    let mut lhs_vars = Vec::with_capacity(lhs.len());
    for (var, &e) in short.vars.iter().zip(lhs) {
        let var = var.unwrap_or_else(|| new_var(check, VarKind::Local, span(check, e).pos, blank));
        lhs_vars.push(var);
    }
    init_vars(check, &lhs_vars, rhs, None);
    process_delayed(check, top);
    if short.new_vars.is_empty() && !short.failed {
        let msg = "no new variables on left side of :=".to_owned();
        soft_error(check, at, Code::NoNewVar, msg);
        return;
    }
    let scope_pos = rhs.last().map_or(Pos::NONE, |&last| span(check, last).end);
    for var in short.new_vars {
        declare(check, scope, None, var, scope_pos);
    }
}

/// The variable that `e`, on the left of a short variable
/// declaration, is: one of the block or a new one. None is an error.
fn short_lhs<'a>(check: &mut Checker<'a>, short: &mut Short<'a>, e: ExprId) -> Option<ObjId> {
    let Built::Ident(id) = kind(e) else {
        use_lhs(check, &[e]);
        let msg = format!("non-name {} on left side of :=", expr_text(check, Some(e)));
        error(check, span(check, e), Code::BadDecl, msg);
        return None;
    };
    let name = ident_text(check, id);
    if name != "_" && !short.seen.insert(name) {
        let msg = format!("{name} repeated on left side of :=");
        error(check, span(check, e), Code::RepeatedDecl, msg);
        return None;
    }
    let found = check.store.names.find(name);
    let alt = found.and_then(|name| check.store.scopes.lookup(check.env.scope, name));
    if let Some(alt) = alt {
        if let Some(info) = check.found() {
            info.record_use(id, alt);
        }
        let object = check.store.objects.get(alt);
        if object.is_some_and(|object| matches!(object.kind, ObjKind::Var { .. })) {
            return Some(alt);
        }
        let msg = format!("cannot assign to {}", expr_text(check, Some(e)));
        error(check, span(check, e), Code::UnassignableOperand, msg);
        return None;
    }
    let pos = span(check, id).pos;
    let interned = check.store.names.intern(name);
    let var = new_var(check, VarKind::Local, pos, interned);
    if name != "_" {
        short.new_vars.push(var);
    }
    if let Some(info) = check.found() {
        info.record_def(id, Some(var));
    }
    Some(var)
}
