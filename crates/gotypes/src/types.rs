//! The types of Go programs.

use crate::basic::Basic;
use crate::id::{AliasRef, IfaceRef, InstRef, List, NamedRef, ObjId, ScopeId, SigRef, TypeId};
use crate::names::Name;

/// The length of an array: Go's `int64`, as bytes so that a type stays 16
/// bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Len([u8; 8]);

impl Len {
    /// The length `len`. A negative one is unknown.
    #[must_use]
    pub const fn new(len: i64) -> Self {
        Self(len.to_le_bytes())
    }

    /// The length.
    #[must_use]
    pub const fn get(self) -> i64 {
        i64::from_le_bytes(self.0)
    }
}

/// An array type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Array {
    /// The type of the elements.
    pub elem: TypeId,
    /// How many elements.
    pub len: Len,
}

/// The direction of a channel type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChanDir {
    /// `chan T`.
    SendRecv,
    /// `chan<- T`.
    SendOnly,
    /// `<-chan T`.
    RecvOnly,
}

/// A channel type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chan {
    /// The direction.
    pub dir: ChanDir,
    /// The type of the elements.
    pub elem: TypeId,
}

/// A map type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map {
    /// The type of the keys.
    pub key: TypeId,
    /// The type of the elements.
    pub elem: TypeId,
}

/// A struct type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struct {
    /// The fields, each a variable.
    pub fields: List<ObjId>,
    /// Where the tags of the fields start in their pool, plus one: there
    /// are as many as fields. Zero when no field has a tag.
    pub tags: u32,
}

impl Struct {
    /// The tags of the fields: as many as fields, or none.
    #[must_use]
    pub fn tags(self) -> List<Name> {
        let start = self.tags.checked_sub(1);
        start.map_or(List::EMPTY, |start| List::new(start, self.fields.count()))
    }
}

/// A term of a union: `T` or `~T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    /// Whether the term is `~T`.
    pub tilde: bool,
    /// `T`.
    pub typ: TypeId,
}

/// A type parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeParam {
    /// The type name that declares it.
    pub obj: ObjId,
    /// Its place in the list of type parameters that binds it, or
    /// [`TypeParam::UNBOUND`].
    pub index: u32,
    /// The constraint.
    pub bound: Option<TypeId>,
    /// Whether a checker declared it, as Go's `TypeParam.check`: the
    /// type set of its constraint is computed with that checker when
    /// the type under it is asked for first. One that is made with no
    /// checker, as renamed type parameters of a call, computes it
    /// with none.
    pub checked: bool,
}

impl TypeParam {
    /// The place of a type parameter that no list binds yet. Go has -1.
    pub const UNBOUND: u32 = u32::MAX;
}

/// A type. 16 bytes: the large kinds are in tables of the arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// A predeclared type.
    Basic(Basic),
    /// `[N]T`.
    Array(Array),
    /// `[]T`, by the type of its elements.
    Slice(TypeId),
    /// `*T`, by its base type.
    Pointer(TypeId),
    /// `map[K]V`.
    Map(Map),
    /// A channel type.
    Chan(Chan),
    /// The variables of a parameter or result list.
    Tuple(List<ObjId>),
    /// A struct type.
    Struct(Struct),
    /// A union of terms, in an interface.
    Union(List<Term>),
    /// A type parameter.
    TypeParam(TypeParam),
    /// A function type.
    Signature(SigRef),
    /// An interface type.
    Interface(IfaceRef),
    /// A defined type.
    Named(NamedRef),
    /// An alias.
    Alias(AliasRef),
}

/// A function type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    /// The receiver, for a method.
    pub recv: Option<ObjId>,
    /// The parameters: a tuple, or none.
    pub params: Option<TypeId>,
    /// The results: a tuple, or none.
    pub results: Option<TypeId>,
    /// The type parameters.
    pub tparams: List<TypeId>,
    /// The type parameters of the receiver.
    pub rparams: List<TypeId>,
    /// The scope of the function.
    pub scope: Option<ScopeId>,
    /// Whether the last parameter is `...T`.
    pub variadic: bool,
}

impl Interface {
    /// The interface with no method and no embedded type.
    pub const EMPTY: Self = Self {
        methods: List::EMPTY,
        embeddeds: List::EMPTY,
        implicit: false,
        places: Places::Absent,
        live: false,
    };
}

impl Signature {
    /// The signature of `func()`.
    pub const EMPTY: Self = Self {
        recv: None,
        params: None,
        results: None,
        tparams: List::EMPTY,
        rparams: List::EMPTY,
        scope: None,
        variadic: false,
    };
}

/// Whether the embedded elements of an interface have places in a
/// source that a checker reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Places {
    /// They have none, or the checker has let go of them.
    Absent,
    /// Each element has its place.
    Present,
}

/// An interface type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interface {
    /// The methods the interface declares, sorted.
    pub methods: List<ObjId>,
    /// The types the interface embeds, in source order.
    pub embeddeds: List<TypeId>,
    /// Whether the interface stands for a constraint written without
    /// `interface{}`, such as `~int | string`.
    pub implicit: bool,
    /// Whether a checker read the interface from the source it
    /// checks, so that each embedded element has a place there: Go's
    /// `embedPos`. Only at a place does the computation of the type
    /// set ask for the Go version of an element.
    pub places: Places,
    /// Whether a checker made the interface, from the source or by
    /// putting type arguments into one: Go's `check` of an interface.
    /// Only the computation of the type set of such an interface
    /// tells the checker what it finds.
    pub live: bool,
}

/// A defined type: `type T U`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// The type name that declares it.
    pub obj: ObjId,
    /// The underlying type, once it is set. It is no defined type.
    pub underlying: Option<TypeId>,
    /// The type on the right of the declaration that a checker gave it,
    /// which may be a defined type or an alias: Go's `fromRHS`. The
    /// underlying type is then found when it is first asked for.
    pub rhs: Option<TypeId>,
    /// The type parameters.
    pub tparams: List<TypeId>,
    /// The methods, in the order they were added.
    pub methods: List<ObjId>,
    /// What the type was instantiated from. Then `underlying` is none
    /// until the instance is expanded, and `tparams` is empty.
    pub inst: Option<InstRef>,
}

impl Named {
    /// The defined type that `obj` declares, without type parameters and
    /// methods.
    #[must_use]
    pub const fn of(obj: ObjId, underlying: Option<TypeId>) -> Self {
        Self {
            obj,
            underlying,
            rhs: None,
            tparams: List::EMPTY,
            methods: List::EMPTY,
            inst: None,
        }
    }
}

/// An alias: `type A = T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alias {
    /// The type name that declares it.
    pub obj: ObjId,
    /// The type on the right of the declaration, which may be an alias.
    /// None while a checker is still at the declaration.
    pub rhs: Option<TypeId>,
    /// The type the alias stands for, which is no alias. None for an
    /// alias of a checker, whose type is found when it is first asked
    /// for.
    pub actual: Option<TypeId>,
    /// The type parameters. An instance has those of its origin.
    pub tparams: List<TypeId>,
    /// The generic alias this one was instantiated from.
    pub orig: Option<TypeId>,
    /// The type arguments of an instance.
    pub targs: List<TypeId>,
}

impl Alias {
    /// The alias that `obj` declares for `rhs`, which stands for
    /// `actual`.
    #[must_use]
    pub const fn of(obj: ObjId, rhs: TypeId, actual: TypeId) -> Self {
        Self {
            obj,
            rhs: Some(rhs),
            actual: Some(actual),
            tparams: List::EMPTY,
            orig: None,
            targs: List::EMPTY,
        }
    }
}
