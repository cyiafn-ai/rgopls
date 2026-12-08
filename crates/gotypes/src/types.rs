//! The types of Go programs and the arena that holds them.

use std::sync::OnceLock;

use crate::basic::Basic;
use crate::id::{AliasRef, IfaceRef, List, NamedRef, ObjId, ScopeId, SigRef, TypeId, append};
use crate::names::Name;
use crate::typeset::TypeSet;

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
}

/// A defined type: `type T U`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// The type name that declares it.
    pub obj: ObjId,
    /// The underlying type, once it is set. It is no defined type.
    pub underlying: Option<TypeId>,
    /// The type parameters.
    pub tparams: List<TypeId>,
    /// The methods, in the order they were added.
    pub methods: List<ObjId>,
}

/// An alias: `type A = T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alias {
    /// The type name that declares it.
    pub obj: ObjId,
    /// The type on the right of the declaration, which may be an alias.
    pub rhs: TypeId,
    /// The type the alias stands for, which is no alias.
    pub actual: TypeId,
    /// The type parameters.
    pub tparams: List<TypeId>,
}

/// The pools that the lists of types are in.
#[derive(Debug, Default)]
pub struct Pools {
    /// Fields, parameters, results and methods.
    pub objs: Vec<ObjId>,
    /// Embedded types and type parameters.
    pub types: Vec<TypeId>,
    /// The terms of unions.
    pub terms: Vec<Term>,
    /// The tags of struct fields.
    pub tags: Vec<Name>,
}

/// The types of a store. The first are the basic types, in the order of
/// [`Basic::ALL`].
#[derive(Debug)]
pub struct Types {
    /// Every type.
    nodes: Vec<Type>,
    /// The lists.
    pools: Pools,
    /// The function types.
    signatures: Vec<Signature>,
    /// The interface types.
    interfaces: Vec<Interface>,
    /// The type set of each interface, once it was asked for.
    sets: Vec<OnceLock<TypeSet>>,
    /// The defined types.
    nameds: Vec<Named>,
    /// The aliases.
    aliases: Vec<Alias>,
}

/// Appends `item` to a table and names it, or names the first item when
/// the table is full.
fn stored<T, R>(table: &mut Vec<T>, item: T, at: fn(usize) -> Option<R>, first: R) -> R {
    at(table.len()).map_or(first, |id| {
        table.push(item);
        id
    })
}

impl Types {
    /// The basic types.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: Basic::ALL.map(Type::Basic).to_vec(),
            pools: Pools::default(),
            signatures: Vec::new(),
            interfaces: Vec::new(),
            sets: Vec::new(),
            nameds: Vec::new(),
            aliases: Vec::new(),
        }
    }

    /// How many types there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether there is no type, which is never so.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The type `id` names. An id of another store may name the invalid
    /// type.
    #[must_use]
    pub fn get(&self, id: TypeId) -> Type {
        let node = self.nodes.get(id.index()).copied();
        node.unwrap_or(Type::Basic(Basic::Invalid))
    }

    /// Adds a type. When the arena is full the answer is the invalid type.
    pub fn push(&mut self, typ: Type) -> TypeId {
        stored(&mut self.nodes, typ, TypeId::at, Basic::Invalid.id())
    }

    /// Replaces the type `id` names: Go fills some types after it has
    /// made them.
    pub fn set(&mut self, id: TypeId, typ: Type) {
        if let Some(node) = self.nodes.get_mut(id.index()) {
            *node = typ;
        }
    }

    /// The pools of the lists, to read a list with [`List::of`].
    #[must_use]
    pub const fn pools(&self) -> &Pools {
        &self.pools
    }

    /// The pools of the lists, to add one.
    pub const fn pools_mut(&mut self) -> &mut Pools {
        &mut self.pools
    }

    /// The function type `at` names.
    #[must_use]
    pub fn signature(&self, at: SigRef) -> Signature {
        let found = self.signatures.get(at.index()).copied();
        found.unwrap_or(Signature::EMPTY)
    }

    /// The function type `at` names, to change it.
    pub fn signature_mut(&mut self, at: SigRef) -> Option<&mut Signature> {
        self.signatures.get_mut(at.index())
    }

    /// The interface type `at` names.
    #[must_use]
    pub fn interface(&self, at: IfaceRef) -> Interface {
        let found = self.interfaces.get(at.index()).copied();
        found.unwrap_or(Interface::EMPTY)
    }

    /// The interface type `at` names, to change it.
    pub fn interface_mut(&mut self, at: IfaceRef) -> Option<&mut Interface> {
        self.interfaces.get_mut(at.index())
    }

    /// Where the type set of the interface at `at` is kept.
    pub(crate) fn type_set(&self, at: IfaceRef) -> Option<&OnceLock<TypeSet>> {
        self.sets.get(at.index())
    }

    /// The defined type `at` names.
    #[must_use]
    pub fn named(&self, at: NamedRef) -> Option<Named> {
        self.nameds.get(at.index()).copied()
    }

    /// The defined type `at` names, to change it.
    pub fn named_mut(&mut self, at: NamedRef) -> Option<&mut Named> {
        self.nameds.get_mut(at.index())
    }

    /// The alias `at` names.
    #[must_use]
    pub fn alias(&self, at: AliasRef) -> Option<Alias> {
        self.aliases.get(at.index()).copied()
    }

    /// The alias `at` names, to change it.
    pub fn alias_mut(&mut self, at: AliasRef) -> Option<&mut Alias> {
        self.aliases.get_mut(at.index())
    }

    /// Adds a function type.
    pub fn push_signature(&mut self, signature: Signature) -> TypeId {
        let at = stored(&mut self.signatures, signature, SigRef::at, SigRef::FIRST);
        self.push(Type::Signature(at))
    }

    /// Adds an interface type.
    pub fn push_interface(&mut self, interface: Interface) -> TypeId {
        let at = stored(
            &mut self.interfaces,
            interface,
            IfaceRef::at,
            IfaceRef::FIRST,
        );
        self.sets.resize_with(self.interfaces.len(), OnceLock::new);
        self.push(Type::Interface(at))
    }

    /// Adds a defined type.
    pub fn push_named(&mut self, named: Named) -> TypeId {
        let at = stored(&mut self.nameds, named, NamedRef::at, NamedRef::FIRST);
        self.push(Type::Named(at))
    }

    /// Adds an alias.
    pub fn push_alias(&mut self, alias: Alias) -> TypeId {
        let at = stored(&mut self.aliases, alias, AliasRef::at, AliasRef::FIRST);
        self.push(Type::Alias(at))
    }

    /// Adds a tuple of `vars`, as Go's `NewTuple`: no variable is no
    /// tuple.
    pub fn tuple(&mut self, vars: &[ObjId]) -> Option<TypeId> {
        if vars.is_empty() {
            return None;
        }
        let list = append(&mut self.pools.objs, vars);
        Some(self.push(Type::Tuple(list)))
    }

    /// Adds a union of `terms`, as Go's `NewUnion`.
    pub fn union(&mut self, terms: &[Term]) -> TypeId {
        let list = append(&mut self.pools.terms, terms);
        self.push(Type::Union(list))
    }

    /// The variables of the tuple `id`, as Go's `Tuple.At` over a tuple
    /// that may be nil.
    #[must_use]
    pub fn vars(&self, id: Option<TypeId>) -> &[ObjId] {
        if let Some(Type::Tuple(vars)) = id.map(|id| self.get(id)) {
            vars.of(&self.pools.objs)
        } else {
            &[]
        }
    }
}

impl Default for Types {
    fn default() -> Self {
        Self::new()
    }
}
