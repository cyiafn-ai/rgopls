//! What a renaming asks of an object: its kind in gopls's words,
//! whether it is a method or of the scope of its package, and whether
//! other packages can name it.

use gotypes::{ObjId, ObjKind, Object, Store, Type, VarKind, unalias};

use super::super::objectpath;
use super::super::references::origin;
use super::{Global, Target, Unbuilt};

/// gopls's name for the kind of `object`: `objectKind`.
pub(super) fn kind(store: &Store, object: &Object) -> &'static str {
    match object.kind {
        ObjKind::PkgName { .. } => "imported package name",
        ObjKind::TypeName => "type",
        ObjKind::Var {
            kind: VarKind::Field,
            ..
        } => "field",
        ObjKind::Var { .. } => "var",
        ObjKind::Func { .. } if is_method(store, object) => "method",
        ObjKind::Func { .. } => "func",
        ObjKind::Const(_) => "const",
        ObjKind::Label { .. } => "label",
        ObjKind::Builtin(_) => "builtin",
        ObjKind::Nil => "nil",
    }
}

/// Whether `object` is a function with a receiver.
pub(super) fn is_method(store: &Store, object: &Object) -> bool {
    let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) else {
        return false;
    };
    matches!(object.kind, ObjKind::Func { .. }) && store.types.signature(at).recv.is_some()
}

/// Whether `object` is of the scope of its package.
pub(super) fn package_level(store: &Store, object: &Object) -> bool {
    let scope = object.pkg.and_then(|pkg| store.packages.get(pkg));
    scope.is_some_and(|pkg| object.parent == Some(pkg.scope))
}

/// What other packages name `obj` by, if they can: gopls's object
/// path of an exported object, which it leaves out for type
/// parameters and for parameters and results of functions, and
/// whether packages that import its package through others can name
/// it too: they can a type of the package scope, which they may
/// embed, a field and a method.
///
/// # Errors
///
/// [`Unbuilt::Odd`] where the object path is not built.
pub(super) fn global(store: &Store, obj: ObjId) -> Result<Option<Global>, Unbuilt> {
    let Some(object) = store.objects.get(obj) else {
        return Ok(None);
    };
    if !store.names.is_exported(object.name) {
        return Ok(None);
    }
    let level = package_level(store, object);
    let (local, transitive) = match object.kind {
        ObjKind::TypeName => (
            object.typ.is_some_and(|typ| {
                matches!(store.types.get(unalias(store, typ)), Type::TypeParam(_))
            }),
            level,
        ),
        ObjKind::Var { kind, .. } => (kind != VarKind::Field && !level, kind == VarKind::Field),
        ObjKind::Func { .. } => (false, is_method(store, object)),
        ObjKind::PkgName { .. }
        | ObjKind::Const(_)
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => (false, false),
    };
    if local {
        return Ok(None);
    }
    // gopls names a function by the one it was instantiated from.
    let obj = origin(store, obj);
    let path = objectpath::of(store, obj).map_err(|_unbuilt| Unbuilt::Odd)?;
    let package = object.pkg.and_then(|pkg| store.packages.get(pkg));
    Ok(path.zip(package).map(|(path, package)| Global {
        pos: object.pos,
        target: Target {
            package: store.names.get(package.path).to_owned(),
            path,
        },
        transitive,
    }))
}
