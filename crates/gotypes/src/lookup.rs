//! The lookup of a field or a method of a type by its name: Go's
//! `lookup.go` without the methods that are missing, which `missing.rs`
//! has.

use gosyntax::token::is_exported;
use gounicode::equal_fold;

use crate::compare::{Compare, In};
use crate::embedded::{Members, Pointee, Walk, members};
use crate::id::{ObjId, PkgId, TypeId};
use crate::ids::same_pkg;
use crate::methods::search;
use crate::names::Name;
use crate::object::{ObjKind, Object};
use crate::path::Path;
use crate::store::Store;
use crate::types::{Named, Type};
use crate::typeset::Method;
use crate::under::{as_defined, as_named, unalias};

/// What the lookup of a field or method found: the results of Go's
/// `LookupFieldOrMethod`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// The field or method.
    Found {
        /// The field, or the function that the method is.
        obj: ObjId,
        /// The way to it.
        index: Path,
        /// Whether there was a pointer on the way.
        indirect: bool,
    },
    /// Two fields or methods of that name at one depth. The way is to
    /// the one that was found second.
    Ambiguous(Path),
    /// A method whose receiver is a pointer, of a value that has no
    /// address.
    NeedsPointer,
    /// Nothing of that name.
    Missing,
}

/// The name that is looked for and who asks: Go's `pkg`, `name` and
/// `foldCase`.
pub struct Wanted<'a> {
    pkg: Option<PkgId>,
    text: &'a str,
    /// The name, if the store has it.
    name: Option<Name>,
    /// Whether case does not count. Then the package does not either.
    fold: bool,
}

impl<'a> Wanted<'a> {
    /// The name `text` as package `pkg` writes it.
    pub fn new(store: &Store, pkg: Option<PkgId>, text: &'a str, fold: bool) -> Self {
        let name = store.names.find(text);
        Self {
            pkg,
            text,
            name,
            fold,
        }
    }

    /// The name of `object` as its package writes it.
    pub fn of(store: &'a Store, object: &Object, fold: bool) -> Self {
        Self {
            pkg: object.pkg,
            text: store.names.get(object.name),
            name: Some(object.name),
            fold,
        }
    }

    /// Whether an object of this name is the one, whatever its package.
    fn names(&self, store: &Store, name: Name) -> bool {
        Some(name) == self.name || (self.fold && self.folds(store, name))
    }

    /// Whether `object` is the one, as Go's `sameId`: an exported name
    /// is the same in every package. Where case does not count, the
    /// package does not either.
    ///
    /// Most objects have another name, which two numbers tell, so the
    /// rest is in functions of their own that a walk does not carry in
    /// its loops.
    pub fn is(&self, store: &Store, object: &Object) -> bool {
        if self.fold {
            return self.folds(store, object.name);
        }
        Some(object.name) == self.name && self.sees(store, object)
    }

    /// Whether `name` is the name without its case.
    #[inline(never)]
    fn folds(&self, store: &Store, name: Name) -> bool {
        equal_fold(store.names.get(name), self.text)
    }

    /// Whether the package that asks sees `object`, which has the name.
    #[inline(never)]
    fn sees(&self, store: &Store, object: &Object) -> bool {
        store.names.is_exported(object.name) || same_pkg(store, object.pkg, self.pkg)
    }
}

/// `typ` without the pointer it is, and whether it was one, as Go's
/// `deref`.
pub fn deref(store: &Store, typ: TypeId) -> (TypeId, bool) {
    if let Type::Pointer(elem) = store.types.get(unalias(store, typ)) {
        (elem, true)
    } else {
        (typ, false)
    }
}

/// The type that the field `field` embeds, without the pointer it is,
/// and whether it was one. None for a field that embeds nothing.
pub fn embedded_type(store: &Store, field: ObjId) -> Option<Pointee> {
    let object = store
        .objects
        .get(field)
        .filter(|field| field.is_embedded())?;
    let typ = object.typ.map(|typ| deref(store, typ));
    Some(typ.map_or((None, false), |(typ, pointer)| (Some(typ), pointer)))
}

/// Whether the receiver of the method `func` is a pointer, as Go's
/// `hasPtrRecv`: the receiver says so, and a function that has no type
/// yet remembers it.
pub fn has_ptr_recv(store: &Store, func: &Object) -> bool {
    let node = func.typ.map(|typ| store.types.get(typ));
    if let Some(Type::Signature(signature)) = node
        && let Some(recv) = store.types.signature(signature).recv
    {
        let typ = store.objects.get(recv).and_then(|recv| recv.typ);
        return typ.is_some_and(|typ| deref(store, typ).1);
    }
    matches!(
        func.kind,
        ObjKind::Func {
            has_ptr_recv: true,
            ..
        }
    )
}

/// The method of the defined type `named` that is wanted, and its
/// index, as Go's `lookupMethod`. Go asks whether the type is of the
/// package that asks, not whether the method is.
fn method_of(
    cx: &Compare<'_>,
    (typ, named): (TypeId, &Named),
    wanted: &Wanted<'_>,
) -> Option<(u32, ObjId)> {
    let store = cx.store();
    let owner = store.objects.get(named.obj)?;
    if !(wanted.fold || is_exported(wanted.text) || same_pkg(store, owner.pkg, wanted.pkg)) {
        return None;
    }
    let is_it = |method: ObjId| {
        let method = store.objects.get(method);
        method.is_some_and(|method| wanted.names(store, method.name))
    };
    if named.inst.is_some() {
        return search(cx, (typ, *named), is_it);
    }
    let methods = named.methods.of(&store.types.pools().objs);
    let at = methods.iter().position(|&method| is_it(method))?;
    Some((u32::try_from(at).ok()?, *methods.get(at)?))
}

/// The method of a type set that is wanted, and its index, as Go's
/// `methodIndex`.
pub fn method_in(store: &Store, methods: &[Method], wanted: &Wanted<'_>) -> Option<(u32, Method)> {
    let is_it = |method: &Method| {
        let object = store.objects.get(method.obj);
        object.is_some_and(|object| wanted.is(store, object))
    };
    let at = methods.iter().position(is_it)?;
    Some((u32::try_from(at).ok()?, *methods.get(at)?))
}

/// What one depth of a lookup has found.
enum Level {
    /// Nothing yet.
    Nothing,
    /// A field or method `index` of the type at the place `at`.
    One { obj: ObjId, at: usize, index: u32 },
    /// A second one: the lookup is over.
    Two(Path),
}

impl Level {
    /// Takes a field or method that was found in the type at `at`.
    fn take(&mut self, walk: &Walk, found: (u32, ObjId), at: usize) {
        if matches!(self, Self::Two(_)) {
            return;
        }
        let (index, obj) = found;
        let again = matches!(self, Self::One { .. }) || walk.get(at).multiples;
        *self = if again {
            Self::Two(walk.path(at, index))
        } else {
            Self::One { obj, at, index }
        };
    }
}

/// Looks at the field `index` of the struct at the place `at`: it is the
/// one, or its type is looked at one depth further down.
fn look_at_field(
    cx: &Compare<'_>,
    walk: &mut Walk,
    field: (usize, u32, ObjId),
    wanted: &Wanted<'_>,
    level: &mut Level,
) {
    let store = cx.store();
    let (at, index, field) = field;
    let Some(object) = store.objects.get(field) else {
        return;
    };
    if wanted.is(store, object) {
        // Go asserts that the field has a type.
        if object.typ.is_none() {
            cx.fail();
        }
        level.take(walk, (index, field), at);
    } else if matches!(level, Level::Nothing)
        && let Some(typ) = embedded_type(store, field)
    {
        walk.embed(at, index, typ);
    }
}

/// Looks at the type at one place of a walk: its method, its fields, or
/// the methods of its type set.
fn look(cx: &mut Compare<'_>, walk: &mut Walk, at: usize, wanted: &Wanted<'_>, level: &mut Level) {
    let store = cx.store();
    let Some(typ) = walk.get(at).typ else {
        // Go asks an embedded field without a type for its fields.
        cx.fail();
        return;
    };
    if let Some((plain, named)) = as_defined(store, typ) {
        if !walk.enter(store, (plain, named)) {
            return;
        }
        if let Some(method) = method_of(cx, (plain, named), wanted) {
            level.take(walk, method, at);
            return;
        }
    }
    match members(cx, typ) {
        Members::Fields(fields) => {
            for (index, field) in (0..).zip(fields) {
                look_at_field(cx, walk, (at, index, *field), wanted, level);
            }
        }
        Members::Methods(interface, env) => {
            let set = cx.interface_set(interface, env);
            if let Some((index, method)) = method_in(store, &set.methods, wanted) {
                level.take(walk, (index, method.obj), at);
            }
        }
        Members::Neither => {}
    }
}

/// Go's `lookupFieldOrMethodImpl`.
pub fn find(cx: &mut Compare<'_>, typ: TypeId, addressable: bool, wanted: &Wanted<'_>) -> Lookup {
    let store = cx.store();
    if wanted.text == "_" {
        return Lookup::Missing;
    }
    let (typ, pointer) = deref(store, typ);
    // A pointer to an interface has no methods.
    if pointer && cx.interface(In::plain(typ)).is_some() {
        return Lookup::Missing;
    }
    let mut walk = Walk::new(typ, pointer);
    loop {
        let mut level = Level::Nothing;
        for at in walk.level() {
            look(cx, &mut walk, at, wanted, &mut level);
            if matches!(level, Level::Two(_)) {
                break;
            }
        }
        match level {
            Level::Two(index) => return Lookup::Ambiguous(index),
            Level::One { obj, at, index } => {
                let indirect = walk.get(at).indirect;
                let object = store.objects.get(obj);
                let method = object.filter(|object| matches!(object.kind, ObjKind::Func { .. }));
                let by_pointer = method.is_some_and(|method| has_ptr_recv(store, method));
                return if by_pointer && !indirect && !addressable {
                    Lookup::NeedsPointer
                } else {
                    Lookup::Found {
                        obj,
                        index: walk.path(at, index),
                        indirect,
                    }
                };
            }
            Level::Nothing => {}
        }
        if !walk.descend(store) {
            return Lookup::Missing;
        }
    }
}

/// Go's `lookupFieldOrMethod`: a defined pointer type has the fields of
/// what it points to and no methods.
#[inline]
pub fn member(cx: &mut Compare<'_>, typ: TypeId, addressable: bool, wanted: &Wanted<'_>) -> Lookup {
    let store = cx.store();
    if as_named(store, typ).is_some()
        && let Some(under) = cx.under(In::plain(typ))
        && matches!(store.types.get(under.typ), Type::Pointer(_))
    {
        return behind_pointer(cx, under.typ, wanted);
    }
    find(cx, typ, addressable, wanted)
}

/// What a defined pointer type has of the pointer type under it: its
/// fields. It is rare, so it stays out of the callers of [`member`].
#[inline(never)]
fn behind_pointer(cx: &mut Compare<'_>, pointer: TypeId, wanted: &Wanted<'_>) -> Lookup {
    let found = find(cx, pointer, false, wanted);
    let objects = &cx.store().objects;
    let is_method = |obj: &ObjId| {
        let object = objects.get(*obj);
        object.is_some_and(|object| matches!(object.kind, ObjKind::Func { .. }))
    };
    if let Lookup::Found { obj, .. } = &found
        && is_method(obj)
    {
        return Lookup::Missing;
    }
    found
}

/// The field or method `name` of `typ` as package `pkg` sees it, as
/// Go's `LookupFieldOrMethod`.
///
/// A method whose receiver is a pointer is found for a pointer, behind
/// an embedded pointer, and for a value that is `addressable`.
#[must_use]
pub fn lookup_field_or_method(
    store: &Store,
    typ: TypeId,
    addressable: bool,
    wanted: (Option<PkgId>, &str),
) -> Lookup {
    let (pkg, name) = wanted;
    let wanted = Wanted::new(store, pkg, name, false);
    member(&mut Compare::new(store), typ, addressable, &wanted)
}

/// The field or method `name` of `typ` as Go's `lookupFieldOrMethodImpl`.
///
/// Package `pkg` looks, in any letter case with `fold`. Unlike
/// [`lookup_field_or_method`], a method of a defined pointer type is
/// found: Go's `missingMethod` asks so.
#[must_use]
pub fn lookup_impl(
    store: &Store,
    typ: TypeId,
    (pkg, name): (Option<PkgId>, &str),
    fold: bool,
) -> Lookup {
    let wanted = Wanted::new(store, pkg, name, fold);
    find(&mut Compare::new(store), typ, false, &wanted)
}

/// The field or method of `typ` named `name` in any letter case.
///
/// The package of the field or method does not count either: Go's
/// `lookupFieldOrMethod` with `foldCase`, which a checker asks to
/// say what a selector may have meant.
#[must_use]
pub fn lookup_any_case(store: &Store, typ: TypeId, addressable: bool, name: &str) -> Lookup {
    let wanted = Wanted::new(store, None, name, true);
    member(&mut Compare::new(store), typ, addressable, &wanted)
}
