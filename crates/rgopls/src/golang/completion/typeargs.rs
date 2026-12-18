//! The type arguments a place expects: the index of a generic type or
//! function, its constraint, and gopls's `inferExpectedTypeArg` with the
//! result types it reads.

use gosyntax::ast::{
    CallExpr, Expr, ExprId, Id, IndexExpr, IndexListExpr, Node, Pos, ReturnStmt, Spec, Stmt,
};
use gotypes::{Basic, Type, TypeId, under};

use super::Completer;
use super::infer::Inference;
use super::place::{
    assign_types, composite_literal_type, enclosing_composite_literal, expr_at, return_type,
    send_type, tv, value_spec_type, var_types,
};
use super::typenames::Site;
use super::types::signature_of;

/// What an index expression on the path says of what is expected: the
/// key of a map, an index, or a type argument.
pub(super) fn expected_key(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    id: Id<IndexExpr>,
) {
    let index = c.tree().get(id);
    if let Some(typ) = indexed_type(c, (index.lbrack, index.rbrack), index.x) {
        match under(c.store, typ).map(|u| c.store.types.get(u)) {
            Some(Type::Map(map)) => inf.obj_type = Some(map.key),
            Some(Type::Slice(_) | Type::Array(_)) => {
                inf.obj_type = Some(Basic::UntypedInt.id());
            }
            _ => {}
        }
        expected_in_index(c, inf, path, i, (typ, 0));
    }
}

/// The type of `x`, which is indexed in the brackets `(lbrack, rbrack)`,
/// where the place is in them.
fn indexed_type(c: &Completer<'_>, (lbrack, rbrack): (Pos, Pos), x: ExprId) -> Option<TypeId> {
    (lbrack < c.pos && c.pos <= rbrack).then(|| tv(c, x).map(|tv| tv.typ))?
}

/// What an index with more than one index on the path says of what
/// is expected: the type argument at the place.
pub(super) fn expected_type_arg(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    id: Id<IndexListExpr>,
) {
    let tree = c.tree();
    let index = tree.get(id);
    if let Some(typ) = indexed_type(c, (index.lbrack, index.rbrack), index.x) {
        let at = expr_at(c, tree.list(index.indices), c.pos);
        expected_in_index(c, inf, path, i, (typ, at));
    }
}

/// What an index on the path says of the type parameter `at` of
/// the generic type or function of the type `typ`.
fn expected_in_index(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    (typ, at): (TypeId, usize),
) {
    if let Some(constraint) = expected_constraint(c, typ, at) {
        inf.obj_type = Some(constraint);
        inf.type_name.wanted = true;
        inf.type_name.site = Site::TypeArgument;
        infer_type_arg(c, path, i + 1, at);
    }
}

/// The constraint of the type parameter `at` of the generic type or
/// function `typ`: gopls's `expectedConstraint`.
fn expected_constraint(c: &Completer<'_>, typ: TypeId, at: usize) -> Option<TypeId> {
    let store = c.store;
    let found = store.types.get(typ);
    let params = if let Type::Named(named) = found {
        store.types.named(named)?.tparams
    } else if let Type::Alias(alias) = found {
        store.types.alias(alias)?.tparams
    } else {
        signature_of(store, typ)?.tparams
    };
    let param = *params.of(&store.types.pools().types).get(at)?;
    let Type::TypeParam(param) = store.types.get(param) else {
        return None;
    };
    param.bound
}

/// gopls's `inferExpectedTypeArg`, as far as it is built: it
/// refuses where gopls would infer the argument from the results.
fn infer_type_arg(c: &mut Completer<'_>, path: &[Node], call_at: usize, at: usize) {
    let Some(&Node::Expr(call)) = path.get(call_at) else {
        return;
    };
    let Expr::Call(id) = call.kind() else {
        return;
    };
    let fun = c.tree().get(id).fun;
    let Some(tv) = tv(c, fun) else {
        return;
    };
    let Type::Signature(sig) = c.store.types.get(tv.typ) else {
        return;
    };
    let sig = c.store.types.signature(sig);
    let expected = expected_result_types(c, call_at);
    let tparams = sig.tparams.len();
    let results = c.store.types.vars(sig.results).len();
    if at < tparams && !expected.is_empty() && results == expected.len() {
        c.refuse(REVERSE);
    }
}

/// The types a call's results are expected to have: gopls's
/// `inferExpectedResultTypes`.
pub(super) fn expected_result_types(c: &Completer<'_>, call_at: usize) -> Vec<Option<TypeId>> {
    let tree = c.tree();
    let Some(&Node::Expr(call)) = c.path.get(call_at) else {
        return Vec::new();
    };
    let Expr::Call(call_id) = call.kind() else {
        return Vec::new();
    };
    let Some(&parent) = c.path.get(call_at + 1) else {
        return Vec::new();
    };
    let call_pos = tree.pos(call);
    if let Node::Expr(x) = parent
        && matches!(x.kind(), Expr::KeyValue(_))
    {
        let lit =
            enclosing_composite_literal(c, c.path.get(call_at..).unwrap_or_default(), call_pos);
        return lit
            .filter(|lit| !lit.wants_fields(c.store))
            .map_or_default(|lit| vec![composite_literal_type(c, lit, call_pos)]);
    }
    if let Node::Spec(spec) = parent
        && let Spec::Value(id) = spec.kind()
    {
        return value_spec_type(c, id).map_or_default(|t| vec![Some(t)]);
    }
    let Node::Stmt(stmt) = parent else {
        return Vec::new();
    };
    match stmt.kind() {
        Stmt::Assign(id) => {
            let (obj_type, assignees) = assign_types(c, id);
            if assignees.is_empty() {
                obj_type.map_or_default(|t| vec![Some(t)])
            } else {
                assignees
            }
        }
        Stmt::Send(id) => send_type(c, id).map_or_default(|t| vec![Some(t)]),
        Stmt::Return(id) => returned_types(c, id, call_id),
        Stmt::Bad(_)
        | Stmt::Decl(_)
        | Stmt::Empty(_)
        | Stmt::Labeled(_)
        | Stmt::Expr(_)
        | Stmt::IncDec(_)
        | Stmt::Go(_)
        | Stmt::Defer(_)
        | Stmt::Branch(_)
        | Stmt::Block(_)
        | Stmt::If(_)
        | Stmt::Case(_)
        | Stmt::Switch(_)
        | Stmt::TypeSwitch(_)
        | Stmt::Comm(_)
        | Stmt::Select(_)
        | Stmt::For(_)
        | Stmt::Range(_) => Vec::new(),
    }
}

/// The types the results of the call `call` in the `return` `id` are
/// expected to have.
fn returned_types(
    c: &Completer<'_>,
    id: Id<ReturnStmt>,
    call: Id<CallExpr>,
) -> Vec<Option<TypeId>> {
    let tree = c.tree();
    let Some(func) = c.enclosing_func else {
        return Vec::new();
    };
    let results = tree.list(tree.get(id).results);
    if expr_at(c, results, c.pos) == 0
        && let Some(tv) = tv(c, tree.get(call).fun)
        && let Type::Signature(at) = c.store.types.get(tv.typ)
    {
        let call_sig = c.store.types.signature(at);
        let enclosing = var_types(c, func.sig.results);
        if c.store.types.vars(call_sig.results).len() == enclosing.len() {
            return enclosing;
        }
    }
    return_type(c, func.sig, id).map_or_default(|t| vec![Some(t)])
}

/// What rgopls answers where gopls infers type arguments from the
/// types the results of a call are expected to have.
pub(super) const REVERSE: &str =
    "rgopls: completion that infers type arguments from expected results is not built yet";
