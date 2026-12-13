//! Comparisons: Go's `comparison` of `expr.go`.

use goconstant::{compare as compare_values, make_bool};
use gosyntax::token::Token;
use gotypes::{
    Basic, Info, Type, TypeId, default_type, incomparable_field, is_type_param, is_valid, settled,
};

use crate::ask::{all_basic, comparable, has_nil, specific, type_set, under};
use crate::assign::assignable_to;
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::INVALID_OP;
use crate::operand::{Mode, Operand, expr_text, kind_of, type_text};
use crate::report::{error, span_of};
use crate::untyped::update_expr_type;

/// Why two operands cannot be compared.
struct Refusal {
    /// Whether the error is at the second operand.
    at_second: bool,
    /// The kind of error.
    code: Code,
    /// What the message says in parentheses, or nothing for Go's
    /// words about the operator.
    cause: String,
}

impl Refusal {
    /// The operator is not defined on an operand.
    const fn undefined(at_second: bool) -> Self {
        Self {
            at_second,
            code: Code::UndefinedOp,
            cause: String::new(),
        }
    }
}

/// Why values of the type `typ` cannot be compared, or nothing for
/// Go's words about the operator: Go's `incomparableCause`.
fn incomparable_cause(check: &mut Checker<'_>, typ: TypeId) -> String {
    let under = under(check.store, typ);
    match under.map(|under| check.store.types.get(under)) {
        Some(Type::Slice(_) | Type::Signature(_) | Type::Map(_)) => {
            format!("{} can only be compared to nil", kind_of(check, typ))
        }
        Some(Type::Array(_)) => format!("{} cannot be compared", type_text(check, typ)),
        Some(Type::Struct(_)) => {
            let field = settled(check.store, |store| incomparable_field(store, typ));
            field.map_or_else(String::new, |field| {
                format!(
                    "struct containing {} cannot be compared",
                    type_text(check, field)
                )
            })
        }
        Some(Type::Interface(_)) => {
            let empty = specific(check.store, typ).is_some_and(|terms| terms.is_empty())
                && !type_set(check.store, under.unwrap_or(typ))
                    .is_some_and(|set| set.terms.is_all());
            if empty {
                "empty type set".to_owned()
            } else {
                "incomparable types in type set".to_owned()
            }
        }
        Some(_) | None => String::new(),
    }
}

/// Whether `x op y` is a comparison that Go allows.
fn comparable_operands(
    check: &mut Checker<'_>,
    x: &Operand,
    y: &Operand,
    op: Token,
) -> Result<(), Refusal> {
    let matched = assignable_to(check, x, y.typ, false).is_ok()
        || assignable_to(check, y, x.typ, false).is_ok();
    if !matched {
        let (x, y) = (type_text(check, x.typ), type_text(check, y.typ));
        return Err(Refusal {
            at_second: true,
            code: Code::MismatchedTypes,
            cause: format!("mismatched types {x} and {y}"),
        });
    }
    if !matches!(op, Token::Eql | Token::Neq) {
        let mut ordered = |typ| all_basic(check.store, typ, Info::ORDERED);
        return match (ordered(x.typ), ordered(y.typ)) {
            (true, true) => Ok(()),
            (first, _) => Err(Refusal::undefined(first)),
        };
    }
    if x.is_nil() || y.is_nil() {
        let other = if x.is_nil() { y.typ } else { x.typ };
        return if has_nil(check.store, other) {
            Ok(())
        } else {
            Err(Refusal::undefined(true))
        };
    }
    for (at_second, typ) in [(false, x.typ), (true, y.typ)] {
        if !comparable(check.store, typ) {
            return Err(Refusal {
                at_second,
                code: Code::UndefinedOp,
                cause: incomparable_cause(check, typ),
            });
        }
    }
    Ok(())
}

/// Checks the comparison of `x` and `y`: Go's `comparison`.
///
/// The result is an untyped boolean, a constant if both operands
/// are. Otherwise the operands get their default types.
pub fn comparison(check: &mut Checker<'_>, x: &mut Operand, y: &Operand, op: Token) {
    compare(check, x, y, (op, None));
}

/// Checks the value `x` of a case of a switch on `y`, whose
/// expression reads `tag`: Go's `comparison` with `switchCase`. An
/// error is at the case, in words of its own.
pub fn case_comparison(check: &mut Checker<'_>, x: &mut Operand, y: &Operand, tag: &str) {
    compare(check, x, y, (Token::Eql, Some(tag)));
}

/// Checks the comparison `x op y`, of the case `x` in a switch on the
/// expression `case` if there is one.
fn compare(
    check: &mut Checker<'_>,
    x: &mut Operand,
    y: &Operand,
    (op, in_switch): (Token, Option<&str>),
) {
    if !is_valid(check.store, x.typ) || !is_valid(check.store, y.typ) {
        x.invalidate();
        return;
    }
    if let Err(refusal) = comparable_operands(check, x, y, op) {
        let params = [x.typ, y.typ].map(|typ| is_type_param(check.store, typ));
        // Without a cause Go blames the second operand when it alone
        // is of type-parameter type, also for the place of the error.
        let second = refusal.at_second || (refusal.cause.is_empty() && !params[0] && params[1]);
        let at = if second { y } else { &*x };
        let cause = if !refusal.cause.is_empty() {
            refusal.cause
        } else if params[0] || params[1] {
            format!(
                "type parameter {} cannot use operator {}",
                type_text(check, at.typ),
                op.as_str()
            )
        } else {
            let kind = kind_of(check, at.typ);
            let what = if kind.is_empty() {
                type_text(check, at.typ)
            } else {
                kind.to_owned()
            };
            format!("operator {} not defined on {what}", op.as_str())
        };
        let (msg, at) = match in_switch {
            Some(tag) => (
                format!(
                    "invalid case {} in switch on {tag} ({cause})",
                    expr_text(check, x.expr)
                ),
                &*x,
            ),
            None => (
                format!(
                    "{INVALID_OP}{} {} {} ({cause})",
                    expr_text(check, x.expr),
                    op.as_str(),
                    expr_text(check, y.expr)
                ),
                at,
            ),
        };
        error(check, span_of(check, at), refusal.code, msg);
        x.invalidate();
        return;
    }
    if x.is_const() && y.is_const() {
        x.val = make_bool(compare_values(&x.val, op, &y.val).unwrap_or(false));
    } else {
        x.mode = Mode::Value;
        for operand in [&*x, y] {
            if let Some(expr) = operand.expr {
                let typ = default_type(check.store, operand.typ);
                update_expr_type(check, expr, typ, true);
            }
        }
    }
    x.typ = Basic::UntypedBool.id();
}
