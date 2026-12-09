//! Function types as written: Go's `funcType`, `collectParams` and
//! `declareParams` of `signature.go`.

use gosyntax::ast::{Ellipsis, ExprId, Field, FieldList, FuncType, Id, Ident, Pos};
use gotypes::{List, Name, ObjId, Object, Signature, Type, TypeId, VarKind, new_scope};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::operand::Mode;
use crate::resolve::ident_text;
use crate::scope::declare;
use crate::typexpr::var_type;

/// A parameter or a result, with the identifier that names it.
type Param = (Option<Id<Ident>>, ObjId);

/// The function type that `written` is, the expression `e`: Go's
/// `funcType` for a type without a receiver.
///
/// The parameters and the results are declared in the scope of the
/// function after all their types are read, so no type of a
/// signature sees a parameter of it.
pub fn func_type(check: &mut Checker<'_>, func: Id<FuncType>, e: ExprId) -> TypeId {
    let tree = check.tree();
    let written: FuncType = tree.get(func);
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(e)), lift(tree.end(e))];
    let outer = check.env.scope;
    let scope = new_scope(check.store, Some(outer), extent);
    check.store.scopes.set_func(scope);
    if let Some(info) = check.found() {
        info.record_scope(tree, func, scope);
    }
    check.env.scope = scope;
    let (params, variadic) = collect_params(check, VarKind::Param, Some(written.params));
    let (results, _) = collect_params(check, VarKind::Result, written.results);
    let [_, scope_pos] = extent;
    declare_params(check, &params, scope_pos);
    declare_params(check, &results, scope_pos);
    check.env.scope = outer;
    let tuple = |check: &mut Checker<'_>, list: &[Param]| {
        let vars: Vec<ObjId> = list.iter().map(|&(_, var)| var).collect();
        check.store.types.tuple(&vars)
    };
    let signature = Signature {
        recv: None,
        params: tuple(check, &params),
        results: tuple(check, &results),
        tparams: List::EMPTY,
        rparams: List::EMPTY,
        scope: Some(scope),
        variadic,
    };
    check.store.types.push_signature(signature)
}

/// The parameters or the results of `list`, not yet declared, and
/// whether the last one takes the rest of the arguments: Go's
/// `collectParams`.
///
/// The parser reads `...` only before the type of the last
/// parameter, gives every parameter a name or none, and no parameter
/// the empty name. A tree that is otherwise is declined.
fn collect_params(
    check: &mut Checker<'_>,
    kind_of_var: VarKind,
    list: Option<Id<FieldList>>,
) -> (Vec<Param>, bool) {
    let tree = check.tree();
    let Some(list) = list.map(|list| tree.get::<FieldList>(list)) else {
        return <(Vec<Param>, bool)>::default();
    };
    let fields = tree.list(list.list);
    let mut params = Vec::with_capacity(fields.len());
    let (mut variadic, mut rest) = (false, None);
    for (at, field) in fields.iter().enumerate() {
        let mut written = field.ty;
        if let Built::Ellipsis(dots) = kind(written) {
            let dots: Ellipsis = tree.get(dots);
            let rest_fits = at + 1 == fields.len() && field.names.len() <= 1;
            let Some(elt) = dots
                .elt
                .filter(|_| rest_fits && kind_of_var == VarKind::Param)
            else {
                check.decline(Unchecked::Syntax);
                continue;
            };
            (variadic, rest, written) = (true, Some(field.ty), elt);
        }
        let typ = var_type(check, written);
        let field = (list.list.id(at), *field);
        collect_field(check, &mut params, field, (kind_of_var, written, typ));
    }
    let named = params.iter().filter(|(name, _)| name.is_some()).count();
    if named != 0 && named != params.len() {
        check.decline(Unchecked::Syntax);
    }
    if let (Some(rest), Some(&(_, last))) = (rest, params.last()) {
        let elem = check.store.objects.get(last).and_then(|last| last.typ);
        let slice = elem.map(|elem| check.store.types.push(Type::Slice(elem)));
        if let Some(object) = check.store.objects.get_mut(last) {
            object.typ = slice;
        }
        if let (Some(info), Some(slice)) = (check.found(), slice) {
            info.record(rest, Mode::TypeExpr, slice, None);
        }
    }
    (params, variadic)
}

/// Adds the variables that the field `field` declares with the type
/// `typ`, written as `written`: one for each name, or one without a
/// name that the field itself declares where its type starts, after
/// any `...`.
fn collect_field(
    check: &mut Checker<'_>,
    params: &mut Vec<Param>,
    (id, field): (Id<Field>, Field),
    (kind_of_var, written, typ): (VarKind, ExprId, TypeId),
) {
    let tree = check.tree();
    let lift = |pos: Pos| check.files.lift(check.env.file, pos);
    let pkg = Some(check.pkg);
    let names = tree.list(field.names);
    for &name in names {
        let pos = lift(tree.get(name).pos);
        let text = check.store.names.intern(ident_text(check, name));
        let object = Object::var(kind_of_var, pos, pkg, text).of(Some(typ));
        params.push((Some(name), check.store.objects.push(object)));
    }
    if names.is_empty() {
        let pos = lift(tree.pos(written));
        let object = Object::var(kind_of_var, pos, pkg, Name::EMPTY).of(Some(typ));
        let var = check.store.objects.push(object);
        if let Some(info) = check.found() {
            info.record_implicit(tree, id, var);
        }
        params.push((None, var));
    }
}

/// Declares each parameter of `params` that has a name in the scope
/// of the function: Go's `declareParams`.
fn declare_params(check: &mut Checker<'_>, params: &[Param], scope_pos: Pos) {
    let scope = check.env.scope;
    for &(name, var) in params {
        if let Some(name) = name {
            declare(check, scope, name, var, scope_pos);
        }
    }
}
