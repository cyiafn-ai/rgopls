//! The hints of declared names: gopls's `assignVariableTypes`,
//! `rangeVariableTypes` and `constantValues`.

use goconstant::Kind as ValueKind;
use gosyntax::ast::{AssignStmt, Expr, ExprId, Id, List, Spec, SpecId, ValueSpec};
use gosyntax::token::Token;

use super::{Hint, Shows, Walk, Which};
use crate::golang::objects::object_of;

/// gopls's `variableType`: the type of `x`, after it, as a hint of
/// the kind `which`.
pub(super) fn variable_type(walk: &mut Walk<'_>, which: Which, x: Option<ExprId>) {
    let Some(x) = x else {
        return;
    };
    let Some(typ) = walk.type_of(x) else {
        return;
    };
    let Some(end) = walk.position(walk.tree().end(x)) else {
        return;
    };
    let label = walk.type_text(typ);
    walk.add(which, Hint::new(end, &label, Shows::Type, (true, false)));
}

/// The types of the names that the short variable declaration
/// `assign` declares; nothing for another assignment.
pub(super) fn defined_types(walk: &mut Walk<'_>, assign: Id<AssignStmt>) {
    let assign = walk.tree().get(assign);
    if assign.tok != Token::Define {
        return;
    }
    for &lhs in walk.tree().list(assign.lhs) {
        variable_type(walk, Which::AssignVariableTypes, Some(lhs));
    }
}

/// The types of the names of `value`, a spec of a `var` declaration,
/// when it writes none.
pub(super) fn spec_types(walk: &mut Walk<'_>, value: Id<ValueSpec>) {
    let value = walk.tree().get(value);
    if value.ty.is_some() {
        return;
    }
    for &name in walk.tree().list(value.names) {
        variable_type(walk, Which::AssignVariableTypes, Some(name.into()));
    }
}

/// gopls's `constantValues` for the specs `specs` of a `const`
/// declaration: the values of a spec that has none or whose values
/// are not all literals.
pub(super) fn constant_values(walk: &mut Walk<'_>, specs: List<SpecId>) {
    let store = walk.typed.store;
    for &spec in walk.tree().list(specs) {
        let Spec::Value(value) = spec.kind() else {
            continue;
        };
        let Some(end) = walk.position(walk.tree().end(spec)) else {
            continue;
        };
        let value = walk.tree().get(value);
        let names = walk.tree().list(value.names);
        let values = walk.tree().list(value.values);
        let mut show = values.is_empty();
        let check = names.len() == values.len();
        let mut texts = Vec::new();
        for (at, &name) in names.iter().enumerate() {
            let obj = object_of(walk.typed.info, name);
            let Some(constant) = obj.and_then(|obj| store.objects.value(obj)) else {
                continue;
            };
            if constant.kind() == ValueKind::Unknown {
                continue;
            }
            let value = values.get(at).filter(|_| check).map(|x| x.kind());
            if matches!(value, Some(Expr::Bad(_))) {
                continue;
            }
            if value.is_some_and(|value| !matches!(value, Expr::BasicLit(_))) {
                show |= constant.kind() != ValueKind::Bool;
            }
            texts.push(constant.to_string());
        }
        if !show || texts.is_empty() {
            continue;
        }
        let label = format!("= {}", texts.join(", "));
        walk.add(
            Which::ConstantValues,
            Hint::new(end, &label, Shows::Nothing, (true, false)),
        );
    }
}
