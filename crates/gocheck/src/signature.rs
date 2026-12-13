//! Function types as written: Go's `funcType`, `collectRecv`,
//! `collectParams` and `declareParams` of `signature.go`.

use gosyntax::ast::{
    Ellipsis, ExprId, Field, FieldList, FuncType, Id, Ident, Pos, StarExpr, unparen,
};
use gotypes::{
    Basic, List, Name, ObjId, Object, Signature, Type, TypeId, VarKind, new_scope, type_params,
    unpack,
};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::operand::{Mode, type_text};
use crate::report::{error, soft_error, span};
use crate::resolve::ident_text;
use crate::scope::declare;
use crate::tparams::collect_type_params;
use crate::typexpr::var_type;

/// A parameter or a result, with the identifier that names it.
type Param = (Option<Id<Ident>>, ObjId);

/// The function type `func`, the expression `e`: Go's `funcType`
/// for a type without a receiver.
pub fn func_type(check: &mut Checker<'_>, func: Id<FuncType>, e: ExprId) -> TypeId {
    let tree = check.tree();
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(e)), lift(tree.end(e))];
    let signature = signature(check, func, extent, None, None);
    check.store.types.push_signature(signature)
}

/// The signature `func`, with the receiver of `recv` for a method,
/// whose scope reaches over `extent`: Go's `funcType`.
///
/// The parameters and the results are declared in the scope of the
/// function after all their types are read, so no type of a
/// signature sees a parameter of it. They are seen from the end of
/// the signature on.
pub fn signature(
    check: &mut Checker<'_>,
    func: Id<FuncType>,
    extent: [Pos; 2],
    recv: Option<Id<FieldList>>,
    owner: Option<TypeId>,
) -> Signature {
    let tree = check.tree();
    let written: FuncType = tree.get(func);
    let outer = check.env.scope;
    let scope = new_scope(check.store, Some(outer), extent);
    check.store.scopes.set_func(scope);
    if let Some(info) = check.found() {
        info.record_scope(tree, func, scope);
    }
    check.env.scope = scope;
    let recv = recv.and_then(|list| collect_recv(check, list));
    // The type parameters of a declared function are those of the
    // signature that stands for it while its own is read.
    let tparams = if let (Some(owner), Some(list)) = (owner, written.type_params) {
        collect_type_params(check, owner, list);
        type_params(check.store, owner)
    } else {
        List::EMPTY
    };
    let (params, variadic) = collect_params(check, VarKind::Param, Some(written.params));
    let (results, _) = collect_params(check, VarKind::Result, written.results);
    let scope_pos = check.files.lift(check.env.file, tree.end(func));
    if let Some((Some(name), var)) = recv {
        declare(check, scope, Some(name), var, scope_pos);
    }
    declare_params(check, &params, scope_pos);
    declare_params(check, &results, scope_pos);
    check.env.scope = outer;
    let tuple = |check: &mut Checker<'_>, list: &[Param]| {
        let vars: Vec<ObjId> = list.iter().map(|&(_, var)| var).collect();
        check.store.types.tuple(&vars)
    };
    Signature {
        recv: recv.map(|(_, var)| var),
        params: tuple(check, &params),
        results: tuple(check, &results),
        tparams,
        rparams: List::EMPTY,
        scope: Some(scope),
        variadic,
    }
}

/// The receiver of a method, which `list` holds, with the identifier
/// that names it: Go's `collectRecv` for a receiver without type
/// parameters. Only the first of several receivers counts.
fn collect_recv(check: &mut Checker<'_>, recv: Id<FieldList>) -> Option<Param> {
    let tree = check.tree();
    let written = tree.get::<FieldList>(recv).list;
    let fields = tree.list(written);
    if let (true, Some(last)) = (fields.len() > 1, fields.len().checked_sub(1)) {
        let msg = "method has multiple receivers".to_owned();
        error(check, span(check, written.id(last)), Code::InvalidRecv, msg);
    }
    let field = *fields.first()?;
    let id = written.id(0);
    let base = receiver_base(tree, field.ty).0;
    let typ = var_type(check, field.ty);
    let typ = not_instantiated(check, typ, base);
    let names = tree.list(field.names);
    if let (true, Some(&extra)) = (names.len() > 1, names.last()) {
        let msg = "method has multiple receivers".to_owned();
        error(check, span(check, extra), Code::InvalidRecv, msg);
    }
    let pkg = Some(check.pkg);
    let lift = |pos: Pos| check.files.lift(check.env.file, pos);
    let (name, var) = if let Some(&name) = names.first() {
        let pos = lift(tree.get(name).pos);
        let text = check.store.names.intern(ident_text(check, name));
        let object = Object::var(VarKind::Recv, pos, pkg, text).of(Some(typ));
        (Some(name), check.store.objects.push(object))
    } else {
        let pos = lift(tree.pos(id));
        let object = Object::var(VarKind::Recv, pos, pkg, Name::EMPTY).of(Some(typ));
        let var = check.store.objects.push(object);
        if let Some(info) = check.found() {
            info.record_implicit(tree, id, var);
        }
        (None, var)
    };
    let file = check.env.file;
    later(
        check,
        Delayed::ValidRecv {
            file,
            base,
            recv: var,
        },
    );
    Some((name, var))
}

/// What the pointer type `typ` points to in the end, however many
/// pointers lead there, and any other type itself: Go's `unpointer`,
/// which looks through no name.
fn unpointer(check: &Checker<'_>, mut typ: TypeId) -> TypeId {
    while let Type::Pointer(base) = check.store.types.get(typ) {
        typ = base;
    }
    typ
}

/// The receiver type `typ`, or the invalid type with an error at
/// `base` if an alias on the way to its base type stands for an
/// instance: no method is declared for one.
fn not_instantiated(check: &mut Checker<'_>, typ: TypeId, base: ExprId) -> TypeId {
    let mut at = unpointer(check, typ);
    while let Type::Alias(alias) = check.store.types.get(at) {
        let rhs = check.store.types.alias(alias).and_then(|alias| alias.rhs);
        let Some(rhs) = rhs else {
            break;
        };
        at = unpointer(check, rhs);
        // Go asks for the type parameters, which unpacks an instance.
        unpack(check.store, at);
        let named = matches!(check.store.types.get(at), Type::Named(_) | Type::Alias(_));
        if named && !type_params(check.store, at).is_empty() {
            let msg = format!(
                "cannot define new methods on instantiated type {}",
                type_text(check, at)
            );
            error(check, span(check, base), Code::InvalidRecv, msg);
            return Basic::Invalid.id();
        }
    }
    typ
}

/// The base type of the receiver type `written` without parentheses,
/// and whether a pointer leads to it: Go's `unpackRecv` without type
/// parameters.
pub fn receiver_base(tree: &gosyntax::ast::Tree, written: ExprId) -> (ExprId, bool) {
    let base = unparen(tree, written);
    if let Built::Star(star) = kind(base) {
        return (unparen(tree, tree.get::<StarExpr>(star).x), true);
    }
    (base, false)
}

/// The parameters or the results of `list`, not yet declared, and
/// whether the last one takes the rest of the arguments: Go's
/// `collectParams`.
///
/// `...` anywhere but before the type of the last parameter is an
/// error, and the type after it is read. The parser gives every
/// parameter a name or none, no parameter the empty name, and dots a
/// type after them. A tree that is otherwise is declined.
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
        if let Built::Ellipsis(id) = kind(written) {
            let Some(elt) = tree.get::<Ellipsis>(id).elt else {
                check.decline(Unchecked::Syntax);
                continue;
            };
            written = elt;
            let rest_fits = at + 1 == fields.len() && field.names.len() <= 1;
            if rest_fits && kind_of_var == VarKind::Param {
                (variadic, rest) = (true, Some(field.ty));
            } else {
                let msg = "invalid use of ...".to_owned();
                soft_error(check, span(check, field.ty), Code::InvalidSyntaxTree, msg);
            }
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
            declare(check, scope, Some(name), var, scope_pos);
        }
    }
}
