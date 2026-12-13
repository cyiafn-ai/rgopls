//! `for` statements with a `range` clause: Go's `rangeStmt` and
//! `rangeKeyVal`.

use gosyntax::ast::{ExprId, Id, RangeStmt, StmtId};
use gosyntax::token::Token;
use gotypes::{Basic, Info, NoCommon, ObjId, SigRef, Type, TypeId, VarKind};

use crate::ask::{common_under_if, identical, is_basic};
use crate::assign::{assignment, init_var};
use crate::assignments::assign_var;
use crate::built::{Built, kind};
use crate::builtins::under_of;
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{set_type, type_of};
use crate::expr::expr;
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, soft_error, span, span_of, within};
use crate::resolve::{ident_text, new_var};
use crate::scope::declare;
use crate::stmt::{Ctxt, open_scope, stmt};
use crate::unary::not_send_only;
use crate::version::Since;

/// The types of the two iteration variables that a range clause
/// allows. None is a variable that it does not allow.
type KeyVal = [Option<TypeId>; 2];

/// What every cause starts with that says why a function is no
/// iterator.
const ITERATOR: &str = "func must be func(yield func(...) bool): ";

/// Checks `for key, value = range x { .. }`, with `:=` or `=` or
/// without variables: Go's `rangeStmt`.
///
/// The scope of the statement opens after `x`, and the variables of
/// `:=` are seen from the body on. A variable that the clause does
/// not allow, or whose type is invalid, is not checked at all.
pub fn range_stmt(check: &mut Checker<'_>, inner: Ctxt, id: Id<RangeStmt>) {
    let inner = inner.with(Ctxt::BREAK_OK).with(Ctxt::CONTINUE_OK);
    let s: RangeStmt = check.tree().get(id);
    let mut x = Operand::new();
    expr(check, &mut x, s.x);
    let types = if x.is_valid() {
        key_val_of(check, &x, &s)
    } else {
        [None; 2]
    };
    let outer = open_scope(check, id.into());
    let invalid = Basic::Invalid.id();
    let pairs = [s.key, s.value]
        .into_iter()
        .zip(types)
        .filter_map(|(lhs, typ)| Some((lhs?, typ.filter(|&typ| typ != invalid))));
    let over_int = is_basic(check.store, x.typ, Info::INTEGER);
    if s.tok == Token::Define {
        let mut new_vars = Vec::with_capacity(2);
        for (lhs, typ) in pairs {
            let var = declared(check, lhs, &mut new_vars);
            init(check, (var, lhs), typ.map(|typ| (typ, over_int)), &mut x);
        }
        if new_vars.is_empty() {
            let msg = "no new variables on left side of :=".to_owned();
            error(check, within(check, id, s.tok_pos), Code::NoNewVar, msg);
        }
        let body: StmtId = s.body.into();
        let scope_pos = span(check, body).pos;
        for var in new_vars {
            declare(check, check.env.scope, None, var, scope_pos);
        }
    } else if s.key.is_some() {
        for (lhs, typ) in pairs {
            if let Some(typ) = typ {
                assign(check, lhs, (typ, over_int), &mut x);
            }
        }
    } else if over_int {
        // Without variables an untyped number must still become an
        // `int` or a `rune`.
        assignment(check, &mut x, None, "range clause");
    }
    stmt(check, inner, s.body.into());
    check.env.scope = outer;
}

/// The types of the iteration variables of a range over the valid
/// operand `x`. A clause that cannot range over it, or that has a
/// variable too many, is reported and has no types or one less.
fn key_val_of(check: &mut Checker<'_>, x: &Operand, s: &RangeStmt) -> KeyVal {
    let what = |check: &mut Checker<'_>| operand_text(check, x);
    let (place, code, msg, types) = match range_key_val(check, x.typ) {
        Err(cause) => {
            let colon = if cause.is_empty() { "" } else { ": " };
            let msg = format!("cannot range over {}{colon}{cause}", what(check));
            (span_of(check, x), Code::InvalidRangeExpr, msg, [None; 2])
        }
        Ok(types) => {
            let extra = [s.key, s.value]
                .into_iter()
                .zip(types)
                .zip(["no iteration variables", "only one iteration variable"])
                .find_map(|((lhs, typ), allowed)| Some((lhs.filter(|_| typ.is_none())?, allowed)));
            let Some((lhs, allowed)) = extra else {
                return types;
            };
            let msg = format!("range over {} permits {allowed}", what(check));
            (span(check, lhs), Code::InvalidIterVar, msg, types)
        }
    };
    soft_error(check, place, code, msg);
    types
}

/// The new variable that `lhs` declares on the left of `:=`, which
/// joins `new_vars` unless it is blank. What is no name is an error
/// and gets a blank variable.
fn declared(check: &mut Checker<'_>, lhs: ExprId, new_vars: &mut Vec<ObjId>) -> ObjId {
    let pos = span(check, lhs).pos;
    let Built::Ident(ident) = kind(lhs) else {
        let msg = format!("cannot declare {}", expr_text(check, Some(lhs)));
        error(check, span(check, lhs), Code::InvalidSyntaxTree, msg);
        let blank = check.store.names.intern("_");
        return new_var(check, VarKind::Local, pos, blank);
    };
    let name = ident_text(check, ident);
    let interned = check.store.names.intern(name);
    let var = new_var(check, VarKind::Local, pos, interned);
    if let Some(info) = check.found() {
        info.record_def(ident, Some(var));
    }
    if name != "_" {
        new_vars.push(var);
    }
    var
}

/// A value of the type `typ` that stands where the iteration variable
/// `lhs` is: Go has no better expression for what a range gives.
const fn iterated(lhs: ExprId, typ: TypeId) -> Operand {
    let mut y = Operand::new();
    y.mode = Mode::Value;
    y.expr = Some(lhs);
    y.typ = typ;
    y
}

/// Gives the new variable `var`, which `lhs` declares, its type: the
/// one of the range `x` over an integer, and otherwise the type the
/// range gives. Without a type the variable is invalid, and nothing
/// says that it is not used.
fn init(
    check: &mut Checker<'_>,
    (var, lhs): (ObjId, ExprId),
    typ: Option<(TypeId, bool)>,
    x: &mut Operand,
) {
    match typ {
        None => {
            set_type(check, var, Basic::Invalid.id());
            check.used.insert(var);
        }
        Some((_, true)) => init_var(check, var, x, "range clause"),
        Some((typ, false)) => init_var(check, var, &mut iterated(lhs, typ), "assignment"),
    }
}

/// Assigns to `lhs` what the range gives: the range `x` itself over
/// an integer, which must still be one once the variable gave an
/// untyped `x` its type, and otherwise a value of the type `typ`.
fn assign(check: &mut Checker<'_>, lhs: ExprId, (typ, over_int): (TypeId, bool), x: &mut Operand) {
    if !over_int {
        let y = &mut iterated(lhs, typ);
        assign_var(check, lhs, (None, Some(y)), "assignment");
        return;
    }
    assign_var(check, lhs, (None, Some(x)), "range clause");
    if x.is_valid() && !is_basic(check.store, x.typ, Info::INTEGER) {
        let typ = type_text(check, x.typ);
        let msg = format!("cannot use iteration variable of type {typ}");
        soft_error(check, span(check, lhs), Code::InvalidRangeExpr, msg);
    }
}

/// The types of the key and the value of a range over a value of the
/// type `orig`: Go's `rangeKeyVal`.
///
/// # Errors
///
/// The cause why nothing ranges over the type, which is empty where
/// Go gives none.
fn range_key_val(check: &mut Checker<'_>, orig: TypeId) -> Result<KeyVal, String> {
    let int = Some(Basic::Int.id());
    let lang = check.env.lang;
    let allows = |since: Since| {
        if lang.allows(since) {
            Ok(())
        } else {
            Err(format!("requires {} or later", since.name()))
        }
    };
    // The types of a type set must share what is under them, and a
    // channel among them must give values.
    let shared = common_under_if(check.store, orig, not_send_only).map_err(|none| {
        if let NoCommon::Unfit(chan) = none {
            format!("receive from send-only channel {}", type_text(check, chan))
        } else {
            none.text(check.store, check.qualifier())
        }
    })?;
    match under_of(check, shared) {
        Some(Type::Basic(basic)) if basic.info().any(Info::STRING) => {
            Ok([int, Some(Basic::Rune.id())])
        }
        Some(Type::Basic(basic)) if basic.info().any(Info::INTEGER) => {
            allows(Since::Go1_22)?;
            Ok([Some(orig), None])
        }
        Some(Type::Array(array)) => Ok([int, Some(array.elem)]),
        Some(Type::Slice(elem)) => Ok([int, Some(elem)]),
        Some(Type::Map(map)) => Ok([Some(map.key), Some(map.elem)]),
        Some(Type::Chan(chan)) => Ok([Some(chan.elem), None]),
        Some(Type::Signature(sig)) => {
            allows(Since::Go1_23)?;
            yielded(check, sig)
        }
        Some(_) | None => Err(String::new()),
    }
}

/// The types that the function `sig` hands its one parameter, the
/// yield function, which must answer a `bool`.
///
/// # Errors
///
/// The cause why the function is no iterator.
fn yielded(check: &mut Checker<'_>, sig: SigRef) -> Result<KeyVal, String> {
    let bad = |cause: &str| Err(format!("{ITERATOR}{cause}"));
    let store = &*check.store;
    let sig = store.types.signature(sig);
    let &[parameter] = store.types.vars(sig.params) else {
        return bad("wrong argument count");
    };
    if !store.types.vars(sig.results).is_empty() {
        return bad("unexpected results");
    }
    let Some(yield_typ) = type_of(check, parameter) else {
        return bad("argument is not func");
    };
    let under_yield = match common_under_if(check.store, yield_typ, |_| true) {
        Ok(under_yield) => under_yield,
        Err(none) => {
            let none = none.text(check.store, check.qualifier());
            return Err(format!("{ITERATOR}in yield type, {none}"));
        }
    };
    let store = &*check.store;
    let Type::Signature(func) = store.types.get(under_yield) else {
        return bad("argument is not func");
    };
    let func = store.types.signature(func);
    let type_at = |vars: &[ObjId], at: usize| type_of(check, *vars.get(at)?);
    let params = store.types.vars(func.params);
    if params.len() > 2 {
        return bad("yield func has too many parameters");
    }
    let results = store.types.vars(func.results);
    let result = type_at(results, 0).filter(|_| results.len() == 1);
    let (key_val, variadic) = ([type_at(params, 0), type_at(params, 1)], func.variadic);
    if !result.is_some_and(|result| identical(check.store, result, Basic::Bool.id())) {
        return if result.is_some_and(|result| is_basic(check.store, result, Info::BOOLEAN)) {
            bad("yield func returns user-defined boolean, not bool")
        } else {
            bad("yield func does not return bool")
        };
    }
    if variadic {
        let func = type_text(check, under_yield);
        return Err(format!("yield func of type {func} cannot be variadic"));
    }
    Ok(key_val)
}
