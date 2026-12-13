//! Type parameter lists as written: Go's `collectTypeParams`, `bound`
//! and `declareTypeParam` of `decl.go`.

use gosyntax::ast::{ExprId, Field, FieldList, Id, Ident, Pos, TypeSpec};
use gosyntax::token::Token;
use gotypes::{
    Basic, Interface, Name, ObjId, ObjKind, Object, TypeId, declare_type_param, is_type_param,
    new_scope, set_bound, set_type_params,
};

use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::interfaces::implicit_interface;
use crate::report::{error, soft_error, span};
use crate::resolve::ident_text;
use crate::scope::declare;
use crate::typexpr::type_expr;
use crate::version::Since;

/// Opens the scope of the type parameters of the spec `id`, which
/// reaches over the spec: Go's `openScope` for a type declaration.
/// The caller returns to the scope it was in.
pub fn open_scope(check: &mut Checker<'_>, id: Id<TypeSpec>) {
    let tree = check.tree();
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(id)), lift(tree.end(id))];
    let scope = new_scope(check.store, Some(check.env.scope), extent);
    if let Some(info) = check.found() {
        info.record_spec_scope(tree, id, scope);
    }
    check.env.scope = scope;
}

/// Declares the type parameters of `list` in the scope that is open,
/// makes them the type parameters of the defined type or alias
/// `owner`, and reads their constraints: Go's `collectTypeParams`.
///
/// Every type parameter is declared before the first constraint is
/// read and is seen from the start of the list on, so that a
/// constraint can name any of them and the type itself. Until its
/// constraint is read a type parameter has the invalid type for one.
pub fn collect_type_params(check: &mut Checker<'_>, owner: TypeId, list: Id<FieldList>) {
    let tree = check.tree();
    let fields = tree.list(tree.get(list).list);
    let scope_pos = check.files.lift(check.env.file, tree.pos(list));
    let mut tparams = Vec::new();
    for field in fields {
        for &name in tree.list(field.names) {
            tparams.push(declare_param(check, name, scope_pos));
        }
    }
    set_type_params(check.store, owner, &tparams);
    check.env.in_tparam_list = Some(list);
    let mut rest = tparams.as_slice();
    for field in fields {
        let mut bound = bound(check, field.ty);
        if is_type_param(check.store, bound) {
            let msg = "cannot use a type parameter as constraint".to_owned();
            error(check, span(check, field.ty), Code::MisplacedTypeParam, msg);
            bound = Basic::Invalid.id();
        }
        let count = field.names.len().min(rest.len());
        let (bounded, others) = rest.split_at(count);
        for &param in bounded {
            set_bound(check.store, param, bound);
        }
        rest = others;
    }
    check.env.in_tparam_list = None;
}

/// The constraint that the expression `x` is: Go's `bound`. A `~T`
/// and a union may only be elements of an interface, so each is read
/// as the one element of an implicit interface.
fn bound(check: &mut Checker<'_>, x: ExprId) -> TypeId {
    let tree = check.tree();
    let element = if let Built::Unary(unary) = kind(x) {
        tree.get(unary).op == Token::Tilde
    } else if let Built::Binary(binary) = kind(x) {
        tree.get(binary).op == Token::Or
    } else {
        false
    };
    if element {
        return implicit_interface(check, x);
    }
    let typ = type_expr(check, x);
    // Go writes type parameters that follow each other with one
    // constraint, and each `interface{}` that is written is a type of
    // its own there.
    if typ == check.store.universe.empty_interface {
        return check.store.types.push_interface(Interface::EMPTY);
    }
    typ
}

/// Declares the type parameter that `name` names in the scope that is
/// open, where it is seen from `scope_pos` on: Go's
/// `declareTypeParam`. The checker's `cleanup` makes its constraint
/// an interface.
pub fn declare_param(check: &mut Checker<'_>, name: Id<Ident>, scope_pos: Pos) -> TypeId {
    let pos = check.files.lift(check.env.file, check.tree().get(name).pos);
    let text = check.store.names.intern(ident_text(check, name));
    let (obj, param) = type_param(check, pos, text);
    declare(check, check.env.scope, Some(name), obj, scope_pos);
    param
}

/// A type parameter named `_` at `pos`, which no scope holds: what Go
/// declares for a receiver type parameter that is no name.
pub fn blank_param(check: &mut Checker<'_>, pos: Pos) -> TypeId {
    let text = check.store.names.intern("_");
    type_param(check, pos, text).1
}

/// A new type parameter `text` at `pos`, with its type name.
fn type_param(check: &mut Checker<'_>, pos: Pos, text: Name) -> (ObjId, TypeId) {
    let object = Object::new(ObjKind::TypeName, pos, Some(check.pkg), text);
    let obj = check.store.objects.push(object);
    let param = declare_type_param(check.store, obj);
    check.store.instances.needs_cleanup(param);
    (obj, param)
}

/// The first field of the type parameter list `list`, if it has one:
/// Go's `tparam0`.
pub fn first_param(check: &Checker<'_>, list: Option<Id<FieldList>>) -> Option<Id<Field>> {
    let fields = check.tree().get(list?).list;
    (!fields.is_empty()).then(|| fields.id(0))
}

/// What declares a type parameter list of its own.
#[derive(Clone, Copy)]
pub enum Owner<'a> {
    /// A function, which needs go1.18. `init`, and `main` of package
    /// main, given with the code of the error, must have none.
    Func(Option<(Code, &'a str)>),
    /// A method, which needs go1.27.
    Method,
}

/// What the type parameter list `list` of a function or method that
/// `owner` declares asks, as Go's `collectObjects` does.
pub fn own_type_params(check: &mut Checker<'_>, list: Option<Id<FieldList>>, owner: Owner<'_>) {
    let Some(first) = first_param(check, list) else {
        return;
    };
    let at = span(check, first);
    let (since, what) = match owner {
        Owner::Func(Some((code, name))) => {
            let msg = format!("func {name} must have no type parameters");
            return soft_error(check, at, code, msg);
        }
        Owner::Func(None) => (Since::Go1_18, "type parameter"),
        Owner::Method => (Since::Go1_27, "generic method"),
    };
    check.verify_version(at, since, what);
}
