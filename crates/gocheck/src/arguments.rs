//! Lists of values and the arguments of a call: Go's `multiExpr` and
//! `nth` of `expr.go`, `exprList`, `genericExprList` and `arguments`
//! of `call.go`, and `typesSummary` of `assignments.go`.

use gosyntax::ast::{CallExpr, ExprId, Pos};
use gotypes::{Basic, Info, ObjId, Signature, Type, TypeId, is_typed, is_valid};

use crate::assign::assignment;
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::{Wanted, exclude, expr, generic_expr, raw_expr};
use crate::index::{Indexed, index_expr};
use crate::operand::{Mode, Operand, StandIn, expr_text, type_text};
use crate::report::{Span, at, report, span, span_of, within};

/// Checks the expression `e`, which may have several values, and
/// gives an operand for each: Go's `multiExpr`. Each value of a call
/// with several stands in for the call by its number. With
/// `comma_ok` a value that can come with a second one that says
/// whether it is there comes with it, which stands in as
/// `StandIn::OkValue`.
pub fn multi_expr(check: &mut Checker<'_>, e: ExprId, comma_ok: bool) -> Vec<Operand> {
    let mut x = Operand::new();
    raw_expr(check, &mut x, e, false);
    exclude(check, &mut x, Wanted::Value);
    if let Some(list) = expanded(check, &x, None) {
        let pos = span(check, e).start;
        let list = list
            .into_iter()
            .enumerate()
            .map(|(at, mut value)| {
                value.stand_in = Some((StandIn::Result(at + 1), pos));
                value
            })
            .collect();
        return list;
    }
    if !comma_ok || !matches!(x.mode, Mode::CommaOk | Mode::MapIndex) {
        return vec![x];
    }
    let pos = span(check, e).start;
    // A comma, error expression is a call of cgo, which needs an
    // import.
    let mut ok = Operand::new();
    ok.mode = Mode::Value;
    ok.typ = Basic::UntypedBool.id();
    ok.stand_in = Some((StandIn::OkValue, pos));
    vec![x, ok]
}

/// The values of the valid operand `x` of a call with several, each
/// as an operand of the expression `e`, or none for any other
/// operand.
fn expanded(check: &Checker<'_>, x: &Operand, e: Option<ExprId>) -> Option<Vec<Operand>> {
    if !x.is_valid() || !matches!(check.store.types.get(x.typ), Type::Tuple(_)) {
        return None;
    }
    let vars = check.store.types.vars(Some(x.typ));
    let values = vars.iter().map(|&var| {
        let mut value = Operand::new();
        value.mode = Mode::Value;
        value.expr = e;
        value.typ = type_of_var(check, var);
        value
    });
    Some(values.collect())
}

/// The type of the variable `var`, or the invalid type.
fn type_of_var(check: &Checker<'_>, var: ObjId) -> TypeId {
    let typ = check.store.objects.get(var).and_then(|var| var.typ);
    typ.unwrap_or_else(|| Basic::Invalid.id())
}

/// Checks the expressions `list` and gives an operand for each
/// value: Go's `exprList`. Only one expression can have several.
pub fn expr_list(check: &mut Checker<'_>, list: &[ExprId]) -> Vec<Operand> {
    if let &[e] = list {
        return multi_expr(check, e, false);
    }
    list.iter()
        .map(|&e| {
            let mut x = Operand::new();
            expr(check, &mut x, e);
            x
        })
        .collect()
}

/// Checks the arguments `list` of a call and gives an operand for
/// each value: Go's `genericExprList` while no function is generic.
/// The values of a call that is the only argument stand for that
/// call itself.
///
/// Go reads an index expression first as the instance of a generic
/// function, which is no such instance, and then again: what it
/// reports, it reports twice.
pub fn generic_expr_list(check: &mut Checker<'_>, list: &[ExprId]) -> Vec<Operand> {
    let mut values = Vec::with_capacity(list.len());
    for &e in list {
        if let Some(ix) = Indexed::of(check.tree(), e) {
            index_expr(check, &mut Operand::new(), ix);
        }
        let mut x = Operand::new();
        if let &[_] = list {
            raw_expr(check, &mut x, e, true);
            exclude(check, &mut x, Wanted::Value);
            if let Some(all) = expanded(check, &x, Some(e)) {
                return all;
            }
        } else {
            generic_expr(check, &mut x, e);
        }
        values.push(x);
    }
    values
}

/// The parameters that a call gives arguments to.
pub struct Params {
    /// The type of each parameter.
    pub types: Vec<TypeId>,
    /// Whether the last parameter is `...T`, of the type `[]T`.
    pub variadic: bool,
}

impl Params {
    /// The parameters of the function type `sig`.
    pub fn of(check: &Checker<'_>, sig: Signature) -> Self {
        let vars = check.store.types.vars(sig.params);
        Self {
            types: vars.iter().map(|&var| type_of_var(check, var)).collect(),
            variadic: sig.variadic,
        }
    }
}

/// Checks the arguments `args` of the call `call`, which is `e`, of
/// a function with the parameters `params`: Go's `arguments` while no
/// function is generic.
pub fn arguments(
    check: &mut Checker<'_>,
    (call, e): (CallExpr, ExprId),
    params: &Params,
    args: &mut [Operand],
) {
    let Some(Spread { npars, rest }) = spread(check, (call, e), params, args.len()) else {
        return;
    };
    if args.len() != npars {
        count_error(check, call, params, args, npars);
        return;
    }
    if args.is_empty() {
        return;
    }
    let context = format!("argument to {}", expr_text(check, Some(call.fun)));
    let fixed = params.types.len().saturating_sub(1);
    for (place, a) in args.iter_mut().enumerate() {
        let typ = match rest {
            Some(elem) if place >= fixed => elem,
            Some(_) | None => params
                .types
                .get(place)
                .copied()
                .unwrap_or_else(|| Basic::Invalid.id()),
        };
        assignment(check, a, Some(typ), &context);
    }
}

/// How many parameters the arguments of a call must meet.
struct Spread {
    /// The number of parameters.
    npars: usize,
    /// The type of the elements of the last parameter, where each
    /// argument past the last but one goes to it.
    rest: Option<TypeId>,
}

/// How many parameters the `nargs` arguments of the call `call`, which
/// is `e`, must meet, and the type of the elements of the last one
/// where each argument past the last but one goes to it: a variadic
/// function called without `...`. None after the error that `...` is
/// misplaced.
fn spread(
    check: &mut Checker<'_>,
    (call, e): (CallExpr, ExprId),
    params: &Params,
    nargs: usize,
) -> Option<Spread> {
    let npars = params.types.len();
    let dots = call.ellipsis.is_valid();
    let msg = match (params.variadic, dots) {
        (true, true) => {
            let written = check.tree().list(call.args);
            let &[only] = written else {
                return Some(Spread { npars, rest: None });
            };
            if nargs <= 1 {
                return Some(Spread { npars, rest: None });
            }
            format!(
                "cannot use ... with {nargs}-valued {}",
                expr_text(check, Some(only))
            )
        }
        (true, false) if nargs + 1 >= npars => {
            let last = params.types.last().map(|&last| check.store.types.get(last));
            let rest = if let Some(Type::Slice(elem)) = last {
                Some(elem)
            } else {
                None
            };
            return Some(Spread { npars: nargs, rest });
        }
        // Too few: Go counts one parameter less, which no message
        // shows.
        (_, false) => return Some(Spread { npars, rest: None }),
        (false, true) => format!(
            "cannot use ... in call to non-variadic {}",
            expr_text(check, Some(call.fun))
        ),
    };
    let code = if params.variadic {
        Code::InvalidDotDotDot
    } else {
        Code::NonVariadicDotDotDot
    };
    let at = within(check, e, call.ellipsis);
    report(check, code, false, &[(at, msg)]);
    None
}

/// Reports that the call `call` has another number of arguments
/// `args` than the `npars` that the parameters `params` want.
fn count_error(
    check: &mut Checker<'_>,
    call: CallExpr,
    params: &Params,
    args: &[Operand],
    npars: usize,
) {
    let (place, few) = args.get(npars).map_or_else(
        || (at(check, call.rparen), "not enough"),
        |extra| (span_of(check, extra), "too many"),
    );
    let have: Vec<TypeId> = args.iter().map(|a| a.typ).collect();
    let dots = if call.ellipsis.is_valid() {
        Last::Dots
    } else {
        Last::Plain
    };
    let want = if params.variadic {
        Last::Variadic
    } else {
        Last::Plain
    };
    let fun = expr_text(check, Some(call.fun));
    let parts = [
        (place, format!("{few} arguments in call to {fun}")),
        (
            Span::at(Pos::NONE),
            format!("have {}", types_summary(check, &have, dots)),
        ),
        (
            Span::at(Pos::NONE),
            format!("want {}", types_summary(check, &params.types, want)),
        ),
    ];
    report(check, Code::WrongArgCount, false, &parts);
}

/// What the last of a list of types is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Last {
    /// One type like the others.
    Plain,
    /// The type `[]T` of a variadic parameter, written `...T`.
    Variadic,
    /// The type of an argument followed by `...`.
    Dots,
}

/// The types `list` as a message shows them in parentheses: Go's
/// `typesSummary`. `ending` says what the last one is.
pub fn types_summary(check: &Checker<'_>, list: &[TypeId], ending: Last) -> String {
    let end = list.len().wrapping_sub(1);
    let mut all = Vec::with_capacity(list.len());
    for (place, &typ) in list.iter().enumerate() {
        let text = match (place == end, ending) {
            (true, Last::Variadic) => {
                // The element of a slice is written as it is.
                let text = if let Type::Slice(elem) = check.store.types.get(typ) {
                    type_text(check, elem)
                } else {
                    summary_text(check, typ)
                };
                format!("...{text}")
            }
            (true, Last::Dots) => format!("{}...", summary_text(check, typ)),
            (true | false, Last::Plain | Last::Variadic | Last::Dots) => summary_text(check, typ),
        };
        all.push(text);
    }
    format!("({})", all.join(", "))
}

/// The type `typ` as [`types_summary`] writes it: an untyped number is
/// a number, and any other untyped type is written without the word.
fn summary_text(check: &Checker<'_>, typ: TypeId) -> String {
    let store = &*check.store;
    if !is_valid(store, typ) {
        return "unknown type".to_owned();
    }
    if let (false, Type::Basic(basic)) = (is_typed(store, typ), store.types.get(typ)) {
        if basic.info().any(Info::NUMERIC) {
            return "number".to_owned();
        }
        return type_text(check, typ).replace("untyped ", "");
    }
    type_text(check, typ)
}
