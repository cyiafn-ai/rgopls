//! The elements of an interface as written, a type or a union of
//! terms: Go's `parseUnion`, `parseTilde` and `flattenUnion` of
//! `union.go`, and the check of the terms that waits.

use gosyntax::ast::{ExprId, Tree};
use gosyntax::token::Token;
use gotypes::{
    Basic, List, Qualifier, Term, Type, TypeId, append, is_type_param, is_valid, type_string,
};

use crate::ask::{identical, overlapping_term, type_set, under};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::operand::{Mode, expr_text, type_text};
use crate::report::{error, soft_error, span};
use crate::typexpr::type_expr;

/// How many terms a union may have: Go's `maxTermCount`.
const MOST_TERMS: usize = 100;

/// The terms of the union `x` as written, first the `|` expressions
/// that join them and then the terms: Go's `flattenUnion`.
fn flatten(tree: &Tree, mut x: ExprId) -> (Vec<ExprId>, Vec<ExprId>) {
    let (mut joins, mut terms) = (Vec::new(), Vec::new());
    while let Built::Binary(binary) = kind(x)
        && tree.get(binary).op == Token::Or
    {
        joins.push(x);
        terms.push(tree.get(binary).y);
        x = tree.get(binary).x;
    }
    terms.push(x);
    joins.reverse();
    terms.reverse();
    (joins, terms)
}

/// The type under the `~` of the term `x`, if it has one.
fn tilde(tree: &Tree, x: ExprId) -> Option<ExprId> {
    let Built::Unary(unary) = kind(x) else {
        return None;
    };
    let unary = tree.get(unary);
    (unary.op == Token::Tilde).then_some(unary.x)
}

/// The type of the term `x`, which is `inner` under a `~` if it has
/// one: the type of Go's `parseTilde`. A type parameter is no term.
fn term_type(check: &mut Checker<'_>, x: ExprId, inner: Option<ExprId>) -> TypeId {
    let written = inner.unwrap_or(x);
    let typ = type_expr(check, written);
    if !is_type_param(check.store, typ) {
        return typ;
    }
    let msg = if inner.is_some() {
        let term = expr_text(check, Some(x));
        format!("type in term {term} cannot be a type parameter")
    } else {
        "term cannot be a type parameter".to_owned()
    };
    error(check, span(check, written), Code::MisplacedTypeParam, msg);
    Basic::Invalid.id()
}

/// The type that the element `e` of an interface is: a type, or the
/// union of its terms. Go's `parseUnion`, which is the invalid type
/// for a union of more than 100 terms.
///
/// The terms of the union are checked later, when their types are
/// complete. Every union that Go records, for a `~T` and for the terms
/// up to each `|`, is a part of one list of terms here.
pub fn parse_union(check: &mut Checker<'_>, e: ExprId) -> TypeId {
    let tree = check.tree();
    let (joins, written) = flatten(tree, e);
    let mut terms = Vec::with_capacity(written.len());
    for (at, &x) in written.iter().enumerate() {
        let inner = tilde(tree, x);
        let typ = term_type(check, x, inner);
        let tilde = inner.is_some();
        if written.len() == 1 && !tilde {
            return typ;
        }
        if at == MOST_TERMS {
            let msg = format!(
                "cannot handle more than {MOST_TERMS} union terms (implementation limitation)"
            );
            error(check, span(check, x), Code::InvalidUnion, msg);
        }
        terms.push(Term { tilde, typ });
    }
    let list = append(&mut check.store.types.pools_mut().terms, &terms);
    let part = |check: &mut Checker<'_>, x: ExprId, (skip, len): (u32, u32)| {
        let fits = usize::try_from(len).is_ok_and(|len| len <= MOST_TERMS);
        let typ = if fits {
            let part = List::new(list.first().saturating_add(skip), len);
            check.store.types.push(Type::Union(part))
        } else {
            Basic::Invalid.id()
        };
        if let Some(info) = check.found() {
            info.record(x, Mode::TypeExpr, typ, None);
        }
        typ
    };
    let mut union = Basic::Invalid.id();
    for ((at, &x), term) in (0..).zip(&written).zip(&terms) {
        if term.tilde {
            union = part(check, x, (at, 1));
        }
    }
    for (len, &join) in (2..).zip(&joins) {
        union = part(check, join, (0, len));
    }
    if is_valid(check.store, union) {
        let file = check.env.file;
        later(
            check,
            Delayed::Terms {
                file,
                expr: e,
                union,
            },
        );
    }
    union
}

/// The text of a term in a message, which Go writes with the paths of
/// the packages.
fn term_text(check: &Checker<'_>, term: Term) -> String {
    let tilde = if term.tilde { "~" } else { "" };
    let typ = type_string(check.store, Some(term.typ), Qualifier::Path);
    format!("{tilde}{typ}")
}

/// What is wrong with the term `term` by itself, the type under which
/// is `below`: a `~` before an interface or a type that is not its own
/// underlying type, or an interface that a union cannot have. Nothing
/// for a term that is in order, and for an interface in any case, so
/// `Err` is what Go goes on from to the next term.
fn term_error(check: &mut Checker<'_>, term: Term, below: TypeId) -> Result<(), Option<String>> {
    let typ = type_text(check, term.typ);
    let interface = matches!(check.store.types.get(below), Type::Interface(_));
    if term.tilde && interface {
        return Err(Some(format!("invalid use of ~ ({typ} is an interface)")));
    }
    if term.tilde && !identical(check.store, below, term.typ) {
        let below = type_text(check, below);
        return Err(Some(format!(
            "invalid use of ~ (underlying type of {typ} is {below})"
        )));
    }
    if !interface {
        return Ok(());
    }
    let set = type_set(check.store, below);
    let set = set.map(|set| (!set.methods.is_empty(), set.comparable));
    let text = term_text(check, term);
    let store = &*check.store;
    let comparable = store.objects.get(store.universe.comparable);
    Err(if set.is_some_and(|(methods, _)| methods) {
        Some(format!(
            "cannot use {text} in union ({text} contains methods)"
        ))
    } else if comparable.is_some_and(|comparable| comparable.typ == Some(term.typ)) {
        Some("cannot use comparable in union".to_owned())
    } else if set.is_some_and(|(_, comparable)| comparable) {
        Some(format!(
            "cannot use {text} in union ({text} embeds comparable)"
        ))
    } else {
        None
    })
}

/// Checks the terms of `union`, written as `e`: what Go's `parseUnion`
/// does later. Two terms that share a type are reported, and the
/// package stays usable.
pub fn check_terms(check: &mut Checker<'_>, e: ExprId, union: TypeId) {
    let (_, written) = flatten(check.tree(), e);
    let Type::Union(list) = check.store.types.get(union) else {
        return;
    };
    let terms = list.of(&check.store.types.pools().terms).to_vec();
    for ((at, &term), &x) in terms.iter().enumerate().zip(&written) {
        let Some(below) = under(check.store, term.typ).filter(|_| is_valid(check.store, term.typ))
        else {
            continue;
        };
        match term_error(check, term, below) {
            Err(Some(msg)) => error(check, span(check, x), Code::InvalidUnion, msg),
            Err(None) => {}
            Ok(()) => {
                let before = terms.get(..at).unwrap_or_default();
                if let Some(other) = overlapping_term(check.store, before, term)
                    && let Some(&other) = before.get(other)
                {
                    let msg = format!(
                        "overlapping terms {} and {}",
                        term_text(check, term),
                        term_text(check, other)
                    );
                    soft_error(check, span(check, x), Code::InvalidUnion, msg);
                }
            }
        }
    }
}
