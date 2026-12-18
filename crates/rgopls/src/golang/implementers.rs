//! The defined types of a package that implement an interface, by value
//! or by pointer: the candidates of gopls's hover of a type-switch case
//! and of its fill switch.

use gotypes::{
    ObjId, ObjKind, PkgId, Qualifier, Store, Type, TypeId, identical, is_alias, is_interface,
    pointer_implements, type_string, unalias, under, unmet,
};

/// A defined type of a package, or a pointer to one, which the store
/// has no type for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Implementer {
    /// The defined type.
    Value(TypeId),
    /// A pointer to the defined type.
    Pointer(TypeId),
}

impl Implementer {
    /// Whether a value of this type can be assigned to a value of the
    /// defined type `to`, as Go's `AssignableTo`: where `to` is an
    /// interface, by implementing it, and otherwise by being `to` or, for
    /// a pointer, the underlying type of `to`.
    #[must_use]
    pub fn assignable(self, store: &Store, to: TypeId) -> bool {
        if !is_interface(store, to) {
            return match self {
                Self::Value(typ) => identical(store, typ, to),
                Self::Pointer(_) => under(store, to).is_some_and(|under| self.is(store, under)),
            };
        }
        match self {
            Self::Value(typ) => unmet(store, typ, to, false).is_none(),
            Self::Pointer(base) => pointer_implements(store, base, to),
        }
    }

    /// Whether this is the concrete type `typ`, as Go's `Identical`.
    #[must_use]
    pub fn is(self, store: &Store, typ: TypeId) -> bool {
        match self {
            Self::Value(own) => identical(store, own, typ),
            Self::Pointer(base) => {
                let node = store.types.get(unalias(store, typ));
                matches!(node, Type::Pointer(elem) if identical(store, base, elem))
            }
        }
    }

    /// The type as gopls's hover writes it: without packages.
    #[must_use]
    pub fn text(self, store: &Store) -> String {
        match self {
            Self::Value(typ) => type_string(store, Some(typ), Qualifier::Bare),
            Self::Pointer(base) => format!("*{}", type_string(store, Some(base), Qualifier::Bare)),
        }
    }

    /// The defined type, and whether this is a pointer to it.
    #[must_use]
    pub const fn parts(self) -> (TypeId, bool) {
        match self {
            Self::Value(typ) => (typ, false),
            Self::Pointer(base) => (base, true),
        }
    }
}

/// The defined types of the package `declaring` that can be assigned to
/// `iface`.
///
/// Each is a type the package `this` can name, by value where it
/// implements the interface, else by pointer, in the order of their
/// names: what gopls walks the scope of the package for.
#[must_use]
pub fn implementers(
    store: &Store,
    this: PkgId,
    declaring: PkgId,
    iface: TypeId,
) -> Vec<Implementer> {
    let mut found = Vec::new();
    for obj in by_name(store, declaring) {
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let Some(typ) = object.typ.filter(|_| object.kind == ObjKind::TypeName) else {
            continue;
        };
        let reachable = object.pkg == Some(this) || store.names.is_exported(object.name);
        if is_alias(store, obj) || is_interface(store, typ) || !reachable {
            continue;
        }
        if Implementer::Value(typ).assignable(store, iface) {
            found.push(Implementer::Value(typ));
        } else if Implementer::Pointer(typ).assignable(store, iface) {
            found.push(Implementer::Pointer(typ));
        }
    }
    found
}

/// The objects of the scope of the package `pkg`, in the order of their
/// names: Go's `Scope.Names` with `Scope.Lookup`.
#[must_use]
pub fn by_name(store: &Store, pkg: PkgId) -> Vec<ObjId> {
    let Some(package) = store.packages.get(pkg) else {
        return Vec::new();
    };
    let mut objects: Vec<_> = store.scopes.objects(package.scope).collect();
    objects.sort_by_key(|&obj| {
        store
            .objects
            .get(obj)
            .map(|object| store.names.get(object.name))
    });
    objects
}
