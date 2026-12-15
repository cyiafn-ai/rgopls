//! What a renaming asks of an object: its kind in gopls's words,
//! whether it is a method or of the scope of its package, and whether
//! other packages can name it.

use gotypes::{ObjId, ObjKind, Object, Store, Type, VarKind, unalias};

use super::super::objectpath;
use super::super::references::origin;
use super::Unbuilt;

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

/// Whether other packages can name `obj`: gopls's object path of an
/// exported object, which it leaves out for type parameters and for
/// parameters and results of functions.
///
/// # Errors
///
/// [`Unbuilt::Odd`] where the object path is not built.
pub(super) fn named_outside(store: &Store, obj: ObjId) -> Result<bool, Unbuilt> {
    let Some(object) = store.objects.get(obj) else {
        return Ok(false);
    };
    if !store.names.is_exported(object.name) {
        return Ok(false);
    }
    let local = match object.kind {
        ObjKind::TypeName => object
            .typ
            .is_some_and(|typ| matches!(store.types.get(unalias(store, typ)), Type::TypeParam(_))),
        ObjKind::Var { kind, .. } => kind != VarKind::Field && !package_level(store, object),
        ObjKind::PkgName { .. }
        | ObjKind::Func { .. }
        | ObjKind::Const(_)
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => false,
    };
    if local {
        return Ok(false);
    }
    match objectpath::of(store, origin(store, obj)) {
        Ok(path) => Ok(path.is_some()),
        Err(_unbuilt) => Err(Unbuilt::Odd),
    }
}
