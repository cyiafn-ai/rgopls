//! The candidates of a completion and the objects they name: gopls's
//! `candidate`, with the objects it makes up beside those of the
//! store.

use gosyntax::ast::Pos;
use gotypes::{ObjId, ObjKind, Object, PkgId, TypeId, VarKind};

use super::Completer;

/// An object a candidate names: one of the store, or one the
/// completion made up, such as a variable for a literal or a package
/// the file does not import.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Obj {
    /// An object of the store.
    Real(ObjId),
    /// The made-up object of this number.
    Made(usize),
}

/// What a made-up object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeKind {
    /// A variable: Go's `NewVar`.
    Var,
    /// A type name: Go's `NewTypeName`.
    TypeName,
    /// The name of a package the file does not import, which has no
    /// members: Go's `NewPkgName` of a new package.
    PkgName,
}

/// A made-up object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Its name.
    pub name: String,
    /// Its type.
    pub typ: Option<TypeId>,
    /// What it is.
    pub kind: MadeKind,
    /// Its package.
    pub pkg: Option<PkgId>,
    /// Its place in the store.
    pub pos: Pos,
    /// The object of an invalid type it stands for, if any.
    pub stands_for: Option<StandIn>,
    /// The path of the package it names, for a package name.
    pub imported: Option<String>,
}

/// An import a candidate needs: gopls's `importInfo`, the path and the
/// name the import gives the package where it is not the one goimports
/// assumes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The import path.
    pub path: String,
    /// The name of the import, or nothing.
    pub name: String,
}

/// What gopls's `resolveInvalid` makes of an object whose type is
/// invalid: a variable of a made-up named type, whose name is the type
/// the object was declared with as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandIn {
    /// The object.
    pub origin: ObjId,
    /// The text of the made-up type, as the file would write it.
    pub type_text: String,
}

/// How a candidate is changed where it is inserted: gopls's
/// `typeModKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    /// `*`.
    Dereference,
    /// `&` for a value, `*` for a type name.
    Reference,
    /// `<-`.
    ChanRead,
    /// `[]` of `[]int`.
    SliceType,
    /// `[2]` of `[2]int`.
    ArrayType(i64),
    /// `()` of `foo()`.
    Invoke,
    /// `[:]` of `foo[:]`.
    TakeSlice,
    /// `...` of `foo...`.
    TakeDotDotDot,
    /// `[0]` of `foo[0]`.
    Index,
}

/// A candidate: gopls's `candidate`.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// What it names.
    pub obj: Obj,
    /// How well it fits.
    pub score: f64,
    /// The name with the path to it, as `foo.bar`.
    pub name: String,
    /// What the item shows instead of the type, if anything.
    pub detail: String,
    /// The objects on the way to it in a deep search.
    pub path: Vec<Obj>,
    /// Which of them are called on the way, as bits.
    pub invoke_mask: u16,
    /// How it is changed where it is inserted.
    pub mods: Vec<Mod>,
    /// Whether its address can be taken.
    pub addressable: bool,
    /// The type it is converted to, if any.
    pub convert_to: Option<TypeId>,
    /// The import it needs, if any.
    pub imp: Option<Import>,
}

impl Candidate {
    /// A candidate for `obj` with `score`.
    pub const fn new(obj: Obj, score: f64, addressable: bool) -> Self {
        Self {
            obj,
            score,
            name: String::new(),
            detail: String::new(),
            path: Vec::new(),
            invoke_mask: 0,
            mods: Vec::new(),
            addressable,
            convert_to: None,
            imp: None,
        }
    }

    /// Whether it is changed by `m`.
    pub fn has_mod(&self, m: Mod) -> bool {
        self.mods.contains(&m)
    }
}

/// The object of the store `obj` names, if it names one.
pub(super) fn real<'c>(c: &'c Completer<'_>, obj: Obj) -> Option<&'c Object> {
    match obj {
        Obj::Real(id) => c.store.objects.get(id),
        Obj::Made(_) => None,
    }
}

/// The made-up object `obj` names, if it names one.
pub(super) fn made_obj<'c>(c: &'c Completer<'_>, obj: Obj) -> Option<&'c Made> {
    match obj {
        Obj::Made(at) => c.made.get(at),
        Obj::Real(_) => None,
    }
}

/// Adds a made-up object.
pub(super) fn make(c: &mut Completer<'_>, made: Made) -> Obj {
    c.made.push(made);
    Obj::Made(c.made.len() - 1)
}

/// The name of `obj`.
pub(super) fn name_of<'c>(c: &'c Completer<'_>, obj: Obj) -> &'c str {
    match obj {
        Obj::Real(id) => gotypes::name(c.store, id),
        Obj::Made(at) => c.made.get(at).map_or("", |made| made.name.as_str()),
    }
}

/// The type of `obj`.
pub(super) fn type_of_obj(c: &Completer<'_>, obj: Obj) -> Option<TypeId> {
    match obj {
        Obj::Real(id) => c.store.objects.get(id)?.typ,
        Obj::Made(at) => c.made.get(at)?.typ,
    }
}

/// The package of `obj`.
pub(super) fn pkg_of(c: &Completer<'_>, obj: Obj) -> Option<PkgId> {
    match obj {
        Obj::Real(id) => c.store.objects.get(id)?.pkg,
        Obj::Made(at) => c.made.get(at)?.pkg,
    }
}

/// The place of `obj` in the store.
pub(super) fn pos_of(c: &Completer<'_>, obj: Obj) -> Pos {
    match obj {
        Obj::Real(id) => c.store.objects.get(id).map_or(Pos::NONE, |o| o.pos),
        Obj::Made(at) => c.made.get(at).map_or(Pos::NONE, |made| made.pos),
    }
}

/// Whether the name of `obj` is exported.
pub(super) fn exported(c: &Completer<'_>, obj: Obj) -> bool {
    gosyntax::token::is_exported(name_of(c, obj))
}

/// Whether `obj` is declared in the universe.
pub(super) fn in_universe(c: &Completer<'_>, obj: Obj) -> bool {
    real(c, obj).is_some_and(|object| object.parent == Some(c.store.universe.scope))
}

/// Whether `obj` is a variable: Go's `*types.Var`.
pub(super) fn is_var(c: &Completer<'_>, obj: Obj) -> bool {
    match obj {
        Obj::Real(_) => matches!(real(c, obj).map(|o| o.kind), Some(ObjKind::Var { .. })),
        Obj::Made(at) => c.made.get(at).is_some_and(|m| m.kind == MadeKind::Var),
    }
}

/// Whether `obj` is a type name.
pub(super) fn is_type_name(c: &Completer<'_>, obj: Obj) -> bool {
    match obj {
        Obj::Real(_) => matches!(real(c, obj).map(|o| o.kind), Some(ObjKind::TypeName)),
        Obj::Made(at) => c.made.get(at).is_some_and(|m| m.kind == MadeKind::TypeName),
    }
}

/// Whether `obj` is a function or method.
pub(super) fn is_func(c: &Completer<'_>, obj: Obj) -> bool {
    matches!(real(c, obj).map(|o| o.kind), Some(ObjKind::Func { .. }))
}

/// Whether `obj` is the name of a package.
pub(super) fn is_pkg_name(c: &Completer<'_>, obj: Obj) -> bool {
    match obj {
        Obj::Real(_) => imported_by(c, obj).is_some(),
        Obj::Made(at) => c.made.get(at).is_some_and(|m| m.kind == MadeKind::PkgName),
    }
}

/// The package `obj` stands for, where it names one.
pub(super) fn imported_by(c: &Completer<'_>, obj: Obj) -> Option<PkgId> {
    match obj {
        Obj::Real(id) => {
            let ObjKind::PkgName { imported } = c.store.objects.get(id)?.kind else {
                return None;
            };
            Some(imported)
        }
        Obj::Made(_) => None,
    }
}

/// Whether `obj` is a field.
pub(super) fn is_field(c: &Completer<'_>, obj: Obj) -> bool {
    matches!(
        real(c, obj).map(|o| o.kind),
        Some(ObjKind::Var {
            kind: VarKind::Field,
            ..
        })
    )
}

/// Whether `obj` is an embedded field.
pub(super) fn is_embedded(c: &Completer<'_>, obj: Obj) -> bool {
    matches!(
        real(c, obj).map(|o| o.kind),
        Some(ObjKind::Var { embedded: true, .. })
    )
}
