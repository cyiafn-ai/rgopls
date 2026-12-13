//! The receiver of a method as written: Go's `collectRecv`,
//! `unpackRecv` and `recordParenthesizedRecvTypes`, and the check
//! that its type may have methods, Go's `validRecv`.

use gosyntax::ast::{ExprId, FieldList, Id, Ident, Pos, StarExpr, Tree, unparen};
use gotypes::{
    Basic, List, Name, ObjId, Object, Type, TypeId, VarKind, bind_type_params, deref, is_valid,
    set_bound, substitute, type_params, unalias, unpack,
};

use crate::ask::under;
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::index::Indexed;
use crate::info::Instantiation;
use crate::instances::{generic_name, make_instance};
use crate::operand::{Mode, expr_text, type_text};
use crate::report::{Span, error, span};
use crate::resolve::ident_text;
use crate::tparams::{blank_param, declare_param};
use crate::typexpr::{generic_type, var_type};
use crate::version::Since;

/// A receiver with the identifier that names it, and the type
/// parameters it declares.
pub type Recv = (Option<Id<Ident>>, ObjId, List<TypeId>);

/// The receiver type `written` taken apart: Go's `unpackRecv`.
#[derive(Clone, Copy)]
pub struct Unpacked<'t> {
    /// The base type without parentheses, pointer and type parameters.
    pub base: ExprId,
    /// Whether a pointer leads to the base type.
    pub ptr: bool,
    /// The base type with the type parameters, if it has them.
    pub indexed: Option<Indexed<'t>>,
}

impl<'t> Unpacked<'t> {
    /// The parts of the receiver type `written`.
    pub fn of(tree: &'t Tree, written: ExprId) -> Self {
        let mut base = unparen(tree, written);
        let ptr = if let Built::Star(star) = kind(base) {
            base = unparen(tree, tree.get::<StarExpr>(star).x);
            true
        } else {
            false
        };
        let indexed = Indexed::of(tree, base);
        if let Some(ix) = indexed {
            base = ix.x;
        }
        Self { base, ptr, indexed }
    }
}

/// The receiver of a method, which `list` holds, with the identifier
/// that names it and the type parameters it declares, which are seen
/// from `scope_pos` on: Go's `collectRecv`. Only the first of several
/// receivers counts.
pub fn collect_recv(check: &mut Checker<'_>, recv: Id<FieldList>, scope_pos: Pos) -> Option<Recv> {
    let tree = check.tree();
    let written = tree.get::<FieldList>(recv).list;
    let fields = tree.list(written);
    if let (true, Some(last)) = (fields.len() > 1, fields.len().checked_sub(1)) {
        let msg = "method has multiple receivers".to_owned();
        error(check, span(check, written.id(last)), Code::InvalidRecv, msg);
    }
    let field = *fields.first()?;
    let id = written.id(0);
    let unpacked = Unpacked::of(tree, field.ty);
    let (typ, rparams) = if let Some(ix) = unpacked.indexed {
        generic_recv(check, (field.ty, unpacked), ix, scope_pos)
    } else {
        let typ = var_type(check, field.ty);
        (not_instantiated(check, typ, unpacked.base), List::EMPTY)
    };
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
    let base = unpacked.base;
    later(
        check,
        Delayed::ValidRecv {
            file,
            base,
            recv: var,
        },
    );
    Some((name, var, rparams))
}

/// The type of a receiver `written`, whose base type `ix` has type
/// parameters, and the type parameters it declares: the second half
/// of Go's `collectRecv`. The base type is read before the type
/// parameters are declared, which may have its name.
fn generic_recv(
    check: &mut Checker<'_>,
    (written, unpacked): (ExprId, Unpacked<'_>),
    ix: Indexed<'_>,
    scope_pos: Pos,
) -> (TypeId, List<TypeId>) {
    let base_expr = unpacked.base;
    for arg in ix.indices() {
        if !matches!(kind(arg), Built::Ident(_) | Built::Bad) {
            let msg = format!(
                "receiver type parameter {} must be an identifier",
                expr_text(check, Some(arg))
            );
            error(check, span(check, arg), Code::BadDecl, msg);
        }
    }
    let (typ, cause) = generic_type(check, base_expr);
    let mut base = None;
    if let Some(cause) = cause {
        error(check, span(check, base_expr), Code::InvalidRecv, cause);
    } else if is_valid(check.store, typ) {
        if let Type::Alias(_) = check.store.types.get(typ) {
            let msg = format!(
                "cannot define new methods on generic alias type {}",
                type_text(check, typ)
            );
            error(check, span(check, base_expr), Code::InvalidRecv, msg);
        } else {
            base = Some(typ);
        }
    }
    let rparams: Vec<TypeId> = ix
        .indices()
        .map(|arg| recv_param(check, arg, scope_pos))
        .collect();
    let list = bind_type_params(check.store, &rparams).unwrap_or(List::EMPTY);
    let Some(base) = base else {
        return (Basic::Invalid.id(), list);
    };
    bounds_from(check, base, &rparams, base_expr);
    let at = span(check, base_expr);
    check.verify_version(at, Since::Go1_18, "type instantiation");
    let pos = span(check, written).start;
    let Some(mut recv) = make_instance(check, pos, (base, &rparams)) else {
        return (Basic::Invalid.id(), list);
    };
    if let Some(name) = generic_name(check, base_expr) {
        let targs = gotypes::append(&mut check.store.types.pools_mut().types, &rparams);
        if let Some(info) = check.found() {
            info.record_instance(name, Instantiation { targs, typ: recv });
        }
    }
    if unpacked.ptr && is_valid(check.store, recv) {
        recv = check.store.types.push(Type::Pointer(recv));
    }
    record_parenthesized(check, written, recv);
    (recv, list)
}

/// Declares the receiver type parameter that the index `arg` names,
/// recorded as both a definition and a use and as the type it is.
/// A parameter `_` stands for an index that is no name; Go records
/// it for a name that is in no file.
fn recv_param(check: &mut Checker<'_>, arg: ExprId, scope_pos: Pos) -> TypeId {
    let Built::Ident(name) = kind(arg) else {
        let pos = span(check, arg).start;
        return blank_param(check, pos);
    };
    let param = declare_param(check, name, scope_pos);
    let obj = type_param(check, param).map(|param| param.obj);
    if let (Some(info), Some(obj)) = (check.found(), obj) {
        info.record_use(name, obj);
        info.record(arg, Mode::TypeExpr, param, None);
    }
    param
}

/// Gives each of `rparams` the constraint of the type parameter of
/// the generic type `base` at its place, with the type parameters of
/// `base` in it put in their place too, if there are as many; else an
/// error at `at`.
fn bounds_from(check: &mut Checker<'_>, base: TypeId, rparams: &[TypeId], at: ExprId) {
    let tparams = type_params(check.store, base);
    let tparams = tparams.of(&check.store.types.pools().types).to_vec();
    if tparams.len() != rparams.len() {
        let got = rparams.len();
        let s = if got == 1 { "" } else { "s" };
        let msg = format!(
            "receiver declares {got} type parameter{s}, but receiver base type declares {}",
            tparams.len()
        );
        error(check, span(check, at), Code::BadRecv, msg);
        return;
    }
    let ctxt = check.store.instances.checker();
    for (&recv, &param) in rparams.iter().zip(&tparams) {
        check.mono.record_canon(recv, param);
        let bound = type_param(check, param).and_then(|param| param.bound);
        let substituted = bound.zip(ctxt).and_then(|(bound, ctxt)| {
            substitute(check.store, (&tparams, rparams), None, ctxt, bound)
        });
        match substituted {
            Some(bound) => set_bound(check.store, recv, bound),
            None => check.store.types.stick(),
        }
    }
}

/// The type parameter `typ`, if it is one.
fn type_param(check: &Checker<'_>, typ: TypeId) -> Option<gotypes::TypeParam> {
    if let Type::TypeParam(param) = check.store.types.get(typ) {
        Some(param)
    } else {
        None
    }
}

/// Records `typ` for the receiver type `written` and for each type
/// inside its parentheses and pointer: Go's
/// `recordParenthesizedRecvTypes`.
fn record_parenthesized(check: &mut Checker<'_>, mut written: ExprId, mut typ: TypeId) {
    let tree = check.tree();
    loop {
        if let Some(info) = check.found() {
            info.record(written, Mode::TypeExpr, typ, None);
        }
        if let Built::Paren(paren) = kind(written) {
            written = tree.get(paren).x;
        } else if let (Built::Star(star), Type::Pointer(base)) =
            (kind(written), check.store.types.get(typ))
        {
            written = tree.get::<StarExpr>(star).x;
            typ = base;
        } else {
            return;
        }
    }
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

/// Reports a receiver `recv`, whose base type is written at `base`,
/// that is not a defined type of the package without a pointer or an
/// interface under it: Go's `validRecv`.
pub fn valid_recv(check: &mut Checker<'_>, base: Span, recv: ObjId) {
    let Some(typ) = check.store.objects.get(recv).and_then(|recv| recv.typ) else {
        return;
    };
    let (rtyp, _) = deref(check.store, typ);
    let atyp = unalias(check.store, rtyp);
    if !is_valid(check.store, atyp) {
        return;
    }
    let node = check.store.types.get(atyp);
    let non_local = || {
        format!(
            "cannot define new methods on non-local type {}",
            type_text(check, rtyp)
        )
    };
    let msg = if let Type::Named(at) = node {
        let owner = check.store.types.named(at).map(|named| named.obj);
        let local = owner.and_then(|owner| check.store.objects.get(owner));
        let local = local.is_some_and(|owner| owner.pkg == Some(check.pkg));
        if !local || owner.is_some_and(|owner| made_by_cgo(check, owner)) {
            non_local()
        } else {
            let under = under(check.store, atyp).map(|u| check.store.types.get(u));
            let cause = match under {
                Some(Type::Basic(Basic::UnsafePointer)) => "unsafe.Pointer",
                Some(Type::Pointer(_) | Type::Interface(_)) => "pointer or interface type",
                Some(_) | None => return,
            };
            format!("invalid receiver type {} ({cause})", type_text(check, rtyp))
        }
    } else if matches!(node, Type::Basic(_)) {
        non_local()
    } else {
        format!("invalid receiver type {}", type_text(check, typ))
    };
    error(check, base, Code::InvalidRecv, msg);
}

/// Whether cgo made the type name `obj`: Go's `isCGoTypeObj`.
fn made_by_cgo(check: &Checker<'_>, obj: ObjId) -> bool {
    let Some(object) = check.store.objects.get(obj) else {
        return false;
    };
    if check.store.names.get(object.name).starts_with("_Ctype_") {
        return true;
    }
    let file = check
        .files
        .locate(object.pos)
        .and_then(|(file, _)| check.files.get(file));
    file.is_some_and(|file| {
        let base = file.name.rsplit('/').next().unwrap_or(file.name);
        base.starts_with("_cgo_")
    })
}
