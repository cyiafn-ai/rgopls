//! The text of an object: Go's `ObjectString`, and what Go's `Object`
//! answers from more than its own fields.

use gosyntax::literal::quote;

use crate::basic::Basic;
use crate::declare::{name, path};
use crate::id::{List, ObjId, TypeId};
use crate::object::{ObjKind, Object};
use crate::store::Store;
use crate::types::{Signature, Type};
use crate::typestring::{
    Qualifier, ROOM, Spelling, write_bare_signature, write_signature, write_type, write_type_params,
};
use crate::under::{unalias, under};

/// Whether the type name `obj` declares an alias, as Go's
/// `TypeName.IsAlias`.
#[must_use]
pub fn is_alias(store: &Store, obj: ObjId) -> bool {
    let Some(object) = store.objects.get(obj) else {
        return false;
    };
    let Some(typ) = object.typ else {
        return false;
    };
    let node = store.types.get(typ);
    if let Type::Basic(basic) = node {
        if object.pkg == Some(store.universe.unsafe_pkg) {
            return false;
        }
        object.pkg.is_some()
            || basic.name() != store.names.get(object.name)
            || matches!(basic, Basic::Byte | Basic::Rune)
    } else if let Type::Named(at) = node {
        store.types.named(at).is_none_or(|named| named.obj != obj)
    } else if let Type::TypeParam(param) = node {
        param.obj != obj
    } else {
        true
    }
}

/// The signature of the function `object`, if its type is one.
fn signature_of(store: &Store, object: &Object) -> Option<Signature> {
    if let Type::Signature(at) = store.types.get(object.typ?) {
        Some(store.types.signature(at))
    } else {
        None
    }
}

/// How `pkg` is written before a name: nothing, or its path and a dot.
fn write_prefix(store: &Store, out: &mut String, object: &Object, spelling: Spelling<'_>) {
    let Some(pkg) = object.pkg else {
        return;
    };
    let prefix = spelling.prefix(store, pkg);
    if !prefix.is_empty() {
        out.push_str(&prefix);
        out.push('.');
    }
}

/// How a receiver is written before the name of a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Receiver {
    /// As Go writes it: `(T).`.
    Go,
    /// As gopls's hover writes it: with the name of the receiver, if it
    /// has one that is not `_`, and a space after it: `(r T) `.
    Named,
}

/// Appends the receiver `recv` of a method in parentheses, as `style`
/// says, with what follows it before the name.
fn write_receiver(
    store: &Store,
    out: &mut String,
    recv: &Object,
    spelling: Spelling<'_>,
    style: Receiver,
) {
    out.push('(');
    if let Some(Type::Interface(_)) = recv.typ.map(|typ| store.types.get(typ)) {
        out.push_str("interface");
    } else {
        let name = store.names.get(recv.name);
        if style == Receiver::Named && !name.is_empty() && name != "_" {
            out.push_str(name);
            out.push(' ');
        }
        write_type(store, out, recv.typ, spelling);
    }
    out.push_str(if style == Receiver::Named { ") " } else { ")." });
}

/// Appends the name of the function `object` with its receiver or its
/// package, as Go's `writeFuncName`, with the receiver written as
/// `style` says.
fn write_func_name(
    store: &Store,
    out: &mut String,
    object: &Object,
    spelling: Spelling<'_>,
    style: Receiver,
) {
    if let Some(signature) = signature_of(store, object) {
        let recv = signature.recv.and_then(|recv| store.objects.get(recv));
        if let Some(recv) = recv {
            write_receiver(store, out, recv, spelling, style);
        } else {
            write_prefix(store, out, object, spelling);
        }
    }
    out.push_str(store.names.get(object.name));
}

/// Appends the text of the function `object`: `func`, its name with
/// its receiver written as `style` says, and its signature.
fn write_func(
    store: &Store,
    out: &mut String,
    object: &Object,
    spelling: Spelling<'_>,
    style: Receiver,
) {
    out.push_str("func ");
    write_func_name(store, out, object, spelling, style);
    if let Some(signature) = signature_of(store, object) {
        write_signature(store, out, signature, spelling);
    }
}

/// The name of the function `obj` with its receiver or its package, as
/// Go's `Func.FullName`.
#[must_use]
pub fn full_name(store: &Store, obj: ObjId) -> String {
    let mut out = String::new();
    if let Some(object) = store.objects.get(obj) {
        write_func_name(
            store,
            &mut out,
            object,
            Qualifier::Path.into(),
            Receiver::Go,
        );
    }
    out
}

/// The name of the function `obj` and its type without the names of
/// parameters, as Go's error messages write a method: `funcString`.
///
/// With `packages` the paths are full and the first field that is not
/// exported has its package after it. `None` where Go panics: the
/// function has no function type, or that field no package.
#[must_use]
pub fn func_string(
    store: &Store,
    obj: ObjId,
    qualifier: Qualifier,
    packages: bool,
) -> Option<String> {
    let object = store.objects.get(obj)?;
    let signature = signature_of(store, object)?;
    let qualifier = (!packages).then_some(qualifier);
    let mut out = String::with_capacity(ROOM);
    out.push_str(store.names.get(object.name));
    write_bare_signature(store, &mut out, signature, qualifier).then_some(out)
}

/// The text of the function `obj` as gopls's hover writes it: as Go's
/// `ObjectString`, but with the name of the receiver and a space in
/// place of the dot after it.
#[must_use]
pub fn method_string<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    obj: ObjId,
    spelling: S,
) -> String {
    let mut out = String::with_capacity(ROOM);
    let Some(object) = store.objects.get(obj) else {
        return out;
    };
    write_func(store, &mut out, object, spelling.into(), Receiver::Named);
    out
}

/// The text of `obj`, as Go's `ObjectString`.
#[must_use]
pub fn object_string<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    obj: ObjId,
    spelling: S,
) -> String {
    let mut out = String::with_capacity(ROOM);
    if let Some(object) = store.objects.get(obj) {
        write_object(store, &mut out, obj, object, spelling.into());
    }
    out
}

/// The text of an object like `obj` but of the type `typ`, as Go's
/// `ObjectString` of a variable made anew with the name, the place
/// and the package of another.
#[must_use]
pub fn object_string_as<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    obj: ObjId,
    typ: TypeId,
    spelling: S,
) -> String {
    let mut out = String::with_capacity(ROOM);
    if let Some(object) = store.objects.get(obj) {
        let object = object.of(Some(typ));
        write_object(store, &mut out, obj, &object, spelling.into());
    }
    out
}

/// Appends what the text of `object` starts with: its kind, or all of it
/// for the kinds that have no type to show. The answer is whether the
/// name and the type follow.
fn write_kind(store: &Store, out: &mut String, object: &Object, qf: Spelling<'_>) -> bool {
    let is_param = |typ| matches!(store.types.get(unalias(store, typ)), Type::TypeParam(_));
    match object.kind {
        ObjKind::PkgName { imported } => {
            let (name, path) = (store.names.get(object.name), path(store, imported));
            out.push_str("package ");
            out.push_str(name);
            if !path.is_empty() && path != name {
                out.push_str(" (");
                out.push_str(&quote(path));
                out.push(')');
            }
            return false;
        }
        ObjKind::Func { .. } => {
            write_func(store, out, object, qf, Receiver::Go);
            return false;
        }
        ObjKind::Nil => {
            out.push_str("nil");
            return false;
        }
        ObjKind::Const(_) => out.push_str("const"),
        ObjKind::TypeName if object.typ.is_some_and(is_param) => out.push_str("type parameter"),
        ObjKind::TypeName => out.push_str("type"),
        ObjKind::Var { .. } if object.is_field() => out.push_str("field"),
        ObjKind::Var { .. } => out.push_str("var"),
        ObjKind::Label { .. } => out.push_str("label"),
        ObjKind::Builtin(_) => out.push_str("builtin"),
    }
    true
}

/// Appends the text of the object `obj`, which is `object`.
fn write_object(store: &Store, out: &mut String, obj: ObjId, object: &Object, qf: Spelling<'_>) {
    if !write_kind(store, out, object, qf) {
        return;
    }
    out.push(' ');
    let scope = object.pkg.and_then(|pkg| store.packages.get(pkg));
    let declared = scope.and_then(|pkg| store.scopes.lookup(pkg.scope, object.name));
    if declared == Some(obj) {
        write_prefix(store, out, object, qf);
    }
    out.push_str(store.names.get(object.name));
    let untyped = matches!(object.kind, ObjKind::Label { .. } | ObjKind::Builtin(_));
    let Some(typ) = object.typ.filter(|_| !untyped) else {
        return;
    };
    let is_type = object.kind == ObjKind::TypeName;
    if is_type && matches!(store.types.get(typ), Type::Basic(_)) {
        return;
    }
    let is_any = name(store, obj) == "any" && object.parent == Some(store.universe.scope);
    let behind = if is_type {
        behind_name(store, out, obj, typ, qf)
    } else {
        Some(typ)
    };
    let shown = if is_any {
        Some(store.universe.empty_interface)
    } else {
        behind
    };
    out.push(' ');
    write_type(store, out, shown, qf);
}

/// Appends the type parameters of the type that the type name `obj`
/// declares, and `=` for an alias. The answer is the type to write after
/// it.
fn behind_name(
    store: &Store,
    out: &mut String,
    obj: ObjId,
    typ: TypeId,
    qf: Spelling<'_>,
) -> Option<TypeId> {
    let node = store.types.get(typ);
    let tparams = if let Type::Named(at) = node {
        store.types.named(at).map(|named| named.tparams)
    } else if let Type::Alias(at) = node {
        store.types.alias(at).map(|alias| alias.tparams)
    } else {
        None
    };
    if let Some(tparams) = tparams.filter(|tparams: &List<TypeId>| !tparams.is_empty()) {
        write_type_params(store, out, tparams, qf);
    }
    if is_alias(store, obj) {
        out.push_str(" =");
        let Type::Alias(at) = node else {
            return Some(typ);
        };
        let alias = store.types.alias(at)?;
        return alias.rhs;
    }
    if let Type::TypeParam(param) = node {
        return param.bound;
    }
    under(store, typ)
}
