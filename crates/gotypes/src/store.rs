//! Everything a type check makes, in one place, and the universe it
//! starts with.

use std::collections::HashMap;

use goconstant::{Value, make_bool, make_int64};
use gosyntax::ast::Pos;

use crate::arena::Types;
use crate::basic::Basic;
use crate::id::{ObjId, PkgId, ScopeId, TypeId, append};
use crate::instance::Instances;
use crate::names::{BuildMix, Name, Names};
use crate::object::{Builtin, ObjKind, Object, Objects, VarKind};
use crate::package::{Package, Packages};
use crate::scope::Scopes;
use crate::types::{Alias, Interface, Named, Signature, Type};
use crate::typeset::TypeSet;

/// What Go's package has as globals: the universe scope, package
/// `unsafe`, and the predeclared objects the checker asks for by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Universe {
    /// The universe scope.
    pub scope: ScopeId,
    /// Package `unsafe`.
    pub unsafe_pkg: PkgId,
    /// The type `error`.
    pub error: TypeId,
    /// The interface with no method, which `any` stands for.
    pub empty_interface: TypeId,
    /// The underlying type of `comparable`.
    pub comparable_interface: TypeId,
    /// The type name `any`.
    pub any: ObjId,
    /// The type name `comparable`.
    pub comparable: ObjId,
    /// The constant `iota`.
    pub iota: ObjId,
    /// The type name `unsafe.Pointer`.
    pub pointer: ObjId,
}

/// The types, objects, scopes and packages of one type check, and their
/// names. An id is good in the store that made it and in no other.
#[derive(Debug)]
pub struct Store {
    /// The names.
    pub names: Names,
    /// The types.
    pub types: Types,
    /// The objects.
    pub objects: Objects,
    /// The scopes.
    pub scopes: Scopes,
    /// The packages.
    pub packages: Packages,
    /// What the instances of generic types were made from.
    pub instances: Instances,
    /// The universe.
    pub universe: Universe,
    /// The first position that no file has yet. The files of all
    /// packages that are checked into a store share one row of
    /// positions, as the files of Go's `FileSet` do, so the position
    /// of an object says which file of which package declares it.
    pub next_pos: u32,
    /// Whether the size of a defined type is not constant, for each
    /// one that a checker has asked: what Go keeps as `varSize` with a
    /// defined type, so that a package gets the answer that the
    /// package of the type was given.
    pub var_sizes: HashMap<TypeId, bool, BuildMix>,
    /// Whether a checker found a defined type to hold a value of
    /// itself. Such a type is invalid, but what is under it stays if
    /// something asked for that before, and then its size has no end:
    /// see [`crate::is_endless`].
    pub recursive: bool,
}

/// What the universe is built in.
struct Parts {
    /// The names.
    names: Names,
    /// The types.
    types: Types,
    /// The objects.
    objects: Objects,
    /// The scopes.
    scopes: Scopes,
    /// The universe scope and the scope of package `unsafe`.
    scope: [ScopeId; 2],
    /// Package `unsafe`.
    unsafe_pkg: PkgId,
}

impl Parts {
    /// Declares a predeclared object, as Go's `def`: an exported one is
    /// of package `unsafe`.
    fn def(&mut self, name: &str, object: impl FnOnce(Name) -> Object) -> ObjId {
        let name = self.names.intern(name);
        let mut object = object(name);
        let [universe, unsafe_scope] = self.scope;
        let scope = if self.names.is_exported(name) {
            object.pkg = Some(self.unsafe_pkg);
            unsafe_scope
        } else {
            universe
        };
        object.parent = Some(scope);
        let id = self.objects.push(object);
        self.scopes.insert(scope, name, id);
        id
    }

    /// Declares the name of a type.
    fn def_type(&mut self, name: &str, typ: TypeId) -> ObjId {
        self.def(name, |name| {
            Object::type_name(Pos::NONE, None, name).of(Some(typ))
        })
    }

    /// Declares a constant.
    fn def_const(&mut self, name: &str, typ: Basic, value: Value) -> ObjId {
        let name = self.names.intern(name);
        let [universe, _] = self.scope;
        let mut object = Object::type_name(Pos::NONE, None, name).of(Some(typ.id()));
        object.parent = Some(universe);
        let id = self.objects.push_const(object, value);
        self.scopes.insert(universe, name, id);
        id
    }

    /// Makes the type `error`: a defined type over an interface with the
    /// method `Error() string`.
    fn error(&mut self) -> TypeId {
        let empty = Name::EMPTY;
        let error = self.names.intern("Error");
        let obj = self.def("error", |name| Object::type_name(Pos::NONE, None, name));
        let named = self.types.push_named(Named::of(obj, None));
        let var = |kind, typ| Object::var(kind, Pos::NONE, None, empty).of(Some(typ));
        let recv = self.objects.push(var(VarKind::Recv, named));
        let result = self.objects.push(var(VarKind::Result, Basic::String.id()));
        let results = self.types.tuple(&[result]);
        let signature = self.types.push_signature(Signature {
            recv: Some(recv),
            results,
            ..Signature::EMPTY
        });
        let method = Object::func(Pos::NONE, None, error).of(Some(signature));
        let method = self.objects.push(method);
        let methods = append(&mut self.types.pools_mut().objs, &[method]);
        let interface = self.types.push_interface(Interface {
            methods,
            ..Interface::EMPTY
        });
        if let Type::Named(at) = self.types.get(named)
            && let Some(named) = self.types.named_mut(at)
        {
            named.underlying = Some(interface);
        }
        if let Some(object) = self.objects.get_mut(obj) {
            object.typ = Some(named);
        }
        named
    }
}

impl Store {
    /// A store with the universe and package `unsafe`, and nothing else.
    #[must_use]
    pub fn new() -> Self {
        let mut names = Names::new();
        let mut scopes = Scopes::default();
        let universe = scopes.push(None, [Pos::NONE; 2], false);
        let unsafe_scope = scopes.push(Some(universe), [Pos::NONE; 2], false);
        let unsafe_name = names.intern("unsafe");
        let mut packages = Packages::default();
        let unsafe_pkg = packages.push(Package {
            path: unsafe_name,
            name: unsafe_name,
            scope: unsafe_scope,
            imports: Box::default(),
            complete: true,
            fake: false,
            go_version: Name::EMPTY,
        });
        let mut parts = Parts {
            names,
            types: Types::new(),
            objects: Objects::default(),
            scopes,
            scope: [universe, unsafe_scope],
            unsafe_pkg,
        };
        let universe = predeclared(&mut parts);
        Self {
            names: parts.names,
            types: parts.types,
            objects: parts.objects,
            scopes: parts.scopes,
            packages,
            instances: Instances::default(),
            universe,
            next_pos: 0,
            var_sizes: HashMap::default(),
            recursive: false,
        }
    }

    /// Whether an arena is full. What was made from a full store must not
    /// be read: an id may name another item than the one asked for.
    #[must_use]
    pub fn is_full(&self) -> bool {
        TypeId::at(self.types.len()).is_none()
            || self.objects.is_full()
            || self.scopes.is_full()
            || PkgId::at(self.packages.len()).is_none()
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

/// Declares the predeclared constants, `nil` and the built-in functions.
/// The answer is `iota`.
fn constants(parts: &mut Parts) -> ObjId {
    parts.def_const("true", Basic::UntypedBool, make_bool(true));
    parts.def_const("false", Basic::UntypedBool, make_bool(false));
    let iota = parts.def_const("iota", Basic::UntypedInt, make_int64(0));
    parts.def("nil", |name| {
        Object::new(ObjKind::Nil, Pos::NONE, None, name).of(Some(Basic::UntypedNil.id()))
    });
    for builtin in Builtin::ALL {
        parts.def(builtin.name(), |name| {
            let kind = ObjKind::Builtin(builtin);
            Object::new(kind, Pos::NONE, None, name).of(Some(Basic::Invalid.id()))
        });
    }
    iota
}

/// Declares what Go's `init` of the universe declares, in its order.
fn predeclared(parts: &mut Parts) -> Universe {
    let mut pointer = ObjId::FIRST;
    for basic in Basic::ALL {
        if !basic.name().contains(' ') {
            let obj = parts.def_type(basic.name(), basic.id());
            if basic == Basic::UnsafePointer {
                pointer = obj;
            }
        }
    }
    let error = parts.error();
    let [empty_interface, comparable_interface] =
        [(); 2].map(|()| parts.types.push_interface(Interface::EMPTY));
    if let Type::Interface(at) = parts.types.get(comparable_interface)
        && let Some(kept) = parts.types.type_set(at)
    {
        kept.get_or_init(|| TypeSet::COMPARABLE);
    }
    let any = parts.def("any", |name| Object::type_name(Pos::NONE, None, name));
    let alias = parts
        .types
        .push_alias(Alias::of(any, empty_interface, empty_interface));
    let comparable = parts.def("comparable", |name| {
        Object::type_name(Pos::NONE, None, name)
    });
    let named = parts
        .types
        .push_named(Named::of(comparable, Some(comparable_interface)));
    for (obj, typ) in [(any, alias), (comparable, named)] {
        if let Some(object) = parts.objects.get_mut(obj) {
            object.typ = Some(typ);
        }
    }
    let iota = constants(parts);
    let [scope, _] = parts.scope;
    Universe {
        scope,
        unsafe_pkg: parts.unsafe_pkg,
        error,
        empty_interface,
        comparable_interface,
        any,
        comparable,
        iota,
        pointer,
    }
}
