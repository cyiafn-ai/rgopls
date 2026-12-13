//! An instance of a generic type that the source writes: what Go's
//! `instantiatedType` does once the type arguments are read, and
//! what it puts off, with `recordInstance`, `validateTArgLen` and
//! the call of `verify`.

use gosyntax::ast::{ExprId, FuncType, Id, Ident, Pos};
use gotypes::{
    Basic, List, ObjId, Refused, Type, TypeId, append, hashes, instance, instance_of, settled,
    type_params, unmet_cause, unpack, verify,
};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{decl_of, type_of};
use crate::declinfo::Declares;
use crate::delayed::Delayed;
use crate::index::Indexed;
use crate::info::Instantiation;
use crate::mono::assign;
use crate::report::{Span, error, soft_error, span};
use crate::version::Since;

/// The instance of the generic type `typ` with the type arguments
/// `targs`, which the index expression `ix` writes. An instance that
/// the checker has made of the same type with identical arguments
/// is found again.
///
/// Whether there are as many arguments as type parameters, and
/// whether each satisfies its constraint, is checked when every
/// declaration is done: the type parameters may not have their
/// constraints yet.
pub fn instantiated(
    check: &mut Checker<'_>,
    ix: Indexed<'_>,
    typ: TypeId,
    targs: &[TypeId],
) -> TypeId {
    let at = span(check, ix.e).start;
    // Go counts the type arguments of a generic alias at once: it
    // substitutes them in the right-hand side of the alias here.
    let alias = matches!(check.store.types.get(typ), Type::Alias(_));
    if alias && type_params(check.store, typ).len() != targs.len() {
        if hashes(check.store, typ, targs) {
            counted(check, at, typ, targs.len());
        } else {
            // Go panics where it writes the hash of the instance.
            check.store.types.stick();
        }
        return Basic::Invalid.id();
    }
    let Some(ctxt) = check.store.instances.checker() else {
        check.decline(Unchecked::Full);
        return Basic::Invalid.id();
    };
    let outer = check.store.instances.at(at);
    let made = instance(check.store, (typ, targs), None, ctxt);
    check.store.instances.at(outer);
    let Some(made) = made else {
        // Go panics for a type argument that it cannot write.
        check.store.types.stick();
        return Basic::Invalid.id();
    };
    let targs = append(&mut check.store.types.pools_mut().types, targs);
    let action = Delayed::Instance {
        file: check.env.file,
        expr: ix.e,
        targs,
        made,
    };
    crate::delayed::later(check, action);
    made
}

/// Notes the instance `made` that the index expression `e` writes
/// with `targs` for the name of its generic type, and reports type
/// arguments that are too few or too many, or the first that does
/// not satisfy its constraint: what Go's `instantiatedType` does
/// later. The file of `e` is entered.
pub fn check_instance(check: &mut Checker<'_>, e: ExprId, targs: List<TypeId>, made: TypeId) {
    let tree = check.tree();
    let Some(ix) = Indexed::of(tree, e) else {
        return;
    };
    // A generic type has a name where it gets here: in parentheses it
    // is `cannot use generic type T without instantiation` before.
    let Some(name) = generic_name(check, ix.x) else {
        return;
    };
    if let Some(info) = check.found() {
        info.record_instance(name, Instantiation { targs, typ: made });
    }
    // Go asks the instance for its type parameters, which unpacks it.
    unpack(check.store, made);
    let Some(orig) = origin(check, made) else {
        return;
    };
    let at = span(check, e).start;
    if !counted(check, at, orig, targs.len()) {
        return;
    }
    let Some(ctxt) = check.store.instances.checker() else {
        return;
    };
    let targs = targs.of(&check.store.types.pools().types).to_vec();
    let early = !check.env.lang.allows(Since::Go1_20);
    let outer = check.store.instances.at(at);
    let verified = verify(check.store, orig, &targs, (ctxt, early));
    check.store.instances.at(outer);
    match verified {
        // Go panics on the way.
        None => check.store.types.stick(),
        Some(Ok(())) => record_mono(check, ix, made, &targs),
        Some(Err(Refused::Argument {
            index,
            arg,
            bound,
            unmet,
        })) => {
            let qualifier = check.qualifier();
            let cause = settled(check.store, |store| {
                unmet_cause(store, (arg, bound), &unmet, true, qualifier)
            });
            let at = argument_pos(check, ix, index);
            let msg = cause.unwrap_or_default();
            soft_error(check, Span::at(at), Code::InvalidTypeArg, msg);
        }
        Some(Err(Refused::NotGeneric | Refused::Count { .. })) => {}
    }
}

/// The generic type that `made` is an instance of.
fn origin(check: &Checker<'_>, made: TypeId) -> Option<TypeId> {
    if let Type::Alias(at) = check.store.types.get(made) {
        return check.store.types.alias(at)?.orig;
    }
    instance_of(check.store, made).map(|instance| instance.orig)
}

/// Whether the generic type `orig` has `got` type parameters, which
/// is reported at `at` if not: Go's `validateTArgLen`.
fn counted(check: &mut Checker<'_>, at: Pos, orig: TypeId, got: usize) -> bool {
    let want = type_params(check.store, orig).len();
    if got == want {
        return true;
    }
    let lack = if got < want { "not enough" } else { "too many" };
    let name = if let Type::Alias(alias) = check.store.types.get(orig) {
        check.store.types.alias(alias).map(|alias| alias.obj)
    } else {
        check.store.types.defined(orig).map(|named| named.obj)
    };
    let name = name.map_or("", |name| check.name_of(name));
    let msg = format!("{lack} type arguments for type {name}: have {got}, want {want}");
    error(check, Span::at(at), Code::WrongTypeArgCount, msg);
    false
}

/// The name that the expression `x` gives a generic type by: an
/// identifier, or the selected name of a qualified one.
fn generic_name(check: &Checker<'_>, x: ExprId) -> Option<Id<Ident>> {
    if let Built::Selector(selector) = kind(x) {
        return Some(check.tree().get(selector).sel);
    }
    if let Built::Ident(name) = kind(x) {
        return Some(name);
    }
    None
}

/// Where the type argument `index` of the index expression `ix`
/// starts, or the expression itself if it has none.
fn argument_pos(check: &Checker<'_>, ix: Indexed<'_>, index: usize) -> Pos {
    let written = std::iter::once(&ix.first).chain(ix.rest).nth(index);
    let written = written.map_or(ix.e, |&written| written);
    span(check, written).start
}

/// Notes which type parameter of the instance `made` gets which of
/// the type arguments `targs` that `ix` writes: Go's
/// `mono.recordInstance`.
fn record_mono(check: &mut Checker<'_>, ix: Indexed<'_>, made: TypeId, targs: &[TypeId]) {
    let params = type_params(check.store, made);
    for (index, &targ) in targs.iter().enumerate() {
        let params = params.of(&check.store.types.pools().types);
        let Some(&param) = params.get(index) else {
            break;
        };
        let at = argument_pos(check, ix, index);
        assign(check, at, param, targ);
    }
}

/// Declines the package if `typ`, the type of a function that a name
/// stands for, has type parameters: a generic function is checked
/// where it is declared, and no use of one is built.
#[inline]
pub fn generic_function(check: &mut Checker<'_>, typ: TypeId) {
    if let Type::Signature(at) = check.store.types.get(typ)
        && !check.store.types.signature(at).tparams.is_empty()
    {
        check.decline(Unchecked::Syntax);
    }
}

/// Declines the package if the function `obj`, named where a type is
/// wanted, has type parameters: its type if it has one already, and
/// else its declaration as written, which Go does not check there.
pub fn generic_function_named(check: &mut Checker<'_>, obj: ObjId) {
    if let Some(typ) = type_of(check, obj) {
        return generic_function(check, typ);
    }
    let written = || {
        let decl = check.decls.get(decl_of(check, obj)?)?;
        let Declares::Func(id) = decl.what else {
            return None;
        };
        let tree = &check.files.get(decl.file)?.parsed.tree;
        let list = tree.get::<FuncType>(tree.get(id).ty).type_params?;
        let fields = tree.get(list).list;
        Some(
            tree.list(fields)
                .iter()
                .any(|field| !field.names.is_empty()),
        )
    };
    if written() == Some(true) {
        check.decline(Unchecked::Syntax);
    }
}
