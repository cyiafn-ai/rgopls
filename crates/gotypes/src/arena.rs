//! The arena that holds the types of a store.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::basic::Basic;
use crate::id::{AliasRef, IfaceRef, NamedRef, ObjId, SigRef, TypeId, append};
use crate::names::{BuildMix, Name};
use crate::types::{Alias, Interface, Named, Signature, Struct, Term, Type};
use crate::typeset::TypeSet;
use crate::watch::Watch;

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
    /// The underlying type of each defined type of a checker, once it
    /// was asked for.
    unders: Vec<Late>,
    /// The type each alias of a checker stands for, once it was asked
    /// for.
    actuals: Vec<Late>,
    /// Whether a question was asked that Go's checker does not come
    /// back from.
    stuck: AtomicBool,
    /// The checker that reads source by these types, if one does.
    watch: Watch,
    /// The interfaces made from one that a checker read from source,
    /// by putting type arguments into it, each with that one: they
    /// share the places of its elements. In the order they were made.
    copies: Vec<(IfaceRef, IfaceRef)>,
    /// The types that [`Types::kept`] added, by what they are made of.
    kept: HashMap<Kept, TypeId, BuildMix>,
}

/// What a type that [`Types::kept`] adds is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kept {
    /// A pointer to the type.
    Pointer(TypeId),
    /// A slice of the type.
    Slice(TypeId),
    /// An array of the type of the length.
    Array(TypeId, i64),
}

impl Kept {
    /// What `typ` is made of, for a pointer, slice or array type.
    const fn of(typ: Type) -> Option<Self> {
        if let Type::Pointer(elem) = typ {
            Some(Self::Pointer(elem))
        } else if let Type::Slice(elem) = typ {
            Some(Self::Slice(elem))
        } else if let Type::Array(array) = typ {
            Some(Self::Array(array.elem, array.len.get()))
        } else {
            None
        }
    }
}

/// A type that is found when it is first asked for and kept from then
/// on, also when what it was found from changes: Go's `hasUnder` state
/// of a defined type and the `actual` of an alias.
#[derive(Debug, Default)]
struct Late(AtomicU32);

impl Late {
    /// What stands for a type of a checker that nothing was found for
    /// yet. No type has this number: an arena is full long before.
    const AWAITED: u32 = u32::MAX;

    /// The type, once it was found.
    fn get(&self) -> Option<TypeId> {
        let number = self.0.load(Ordering::Relaxed);
        let found = number.checked_sub(1).filter(|_| number != Self::AWAITED);
        found.map(TypeId::fixed)
    }

    /// Whether a checker made the type and nothing was found yet.
    fn is_awaited(&self) -> bool {
        self.0.load(Ordering::Relaxed) == Self::AWAITED
    }

    /// Keeps the type.
    fn set(&self, typ: TypeId) {
        self.0.store(typ.number(), Ordering::Relaxed);
    }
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
            unders: Vec::new(),
            actuals: Vec::new(),
            stuck: AtomicBool::new(false),
            watch: Watch::default(),
            copies: Vec::new(),
            kept: HashMap::default(),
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

    /// Adds the pointer, slice or array type `typ`, or names
    /// the one this added for the same parts before; adds any other
    /// type. An answer that makes types of the types a checker made,
    /// as a completion does, so leaves the store as large as the
    /// first time.
    pub fn kept(&mut self, typ: Type) -> TypeId {
        let Some(key) = Kept::of(typ) else {
            return self.push(typ);
        };
        if let Some(&id) = self.kept.get(&key) {
            return id;
        }
        let id = self.push(typ);
        self.kept.insert(key, id);
        id
    }

    /// The type that [`Types::kept`] added for `typ` before, if it
    /// did: what an answer that reads a shared store asks, and asks
    /// to have added where there is none.
    #[must_use]
    pub fn found_kept(&self, typ: Type) -> Option<TypeId> {
        self.kept.get(&Kept::of(typ)?).copied()
    }

    /// Replaces the type `id` names: Go fills some types after it has
    /// made them.
    pub fn set(&mut self, id: TypeId, typ: Type) {
        if let Some(node) = self.nodes.get_mut(id.index()) {
            *node = typ;
        }
    }

    /// The pools of the lists, to read a list with [`crate::List::of`].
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

    /// Forgets the type sets that were kept inside a computation
    /// that needed an instance that is not expanded: they are not
    /// the sets, and are computed again.
    pub fn forget_held(&mut self) {
        for at in self.watch.take_held() {
            self.forget_set(at);
        }
    }

    /// What a checker that reads source tells these types and hears
    /// from them.
    #[must_use]
    pub const fn watch(&self) -> &Watch {
        &self.watch
    }

    /// Notes that the interface type `copy` was made from the
    /// interface type `from` with type arguments in place, and has
    /// the places of its elements: Go's `embedPos`, which the two
    /// share.
    pub(crate) fn place_as(&mut self, copy: TypeId, from: TypeId) {
        if let (Type::Interface(copy), Type::Interface(from)) = (self.get(copy), self.get(from)) {
            self.copies.push((copy, self.written(from)));
        }
    }

    /// The interface that a checker read from source and that the
    /// interface at `at` has the places of its elements from: itself,
    /// unless it was made by putting type arguments into another.
    #[must_use]
    pub fn written(&self, at: IfaceRef) -> IfaceRef {
        let found = self.copies.binary_search_by_key(&at, |&(copy, _)| copy);
        found.map_or(at, |found| {
            self.copies.get(found).map_or(at, |&(_, from)| from)
        })
    }

    /// Forgets the type set of the interface at `at`, whose methods
    /// changed.
    pub(crate) fn forget_set(&mut self, at: IfaceRef) {
        if let Some(set) = self.sets.get_mut(at.index()) {
            *set = OnceLock::new();
        }
    }

    /// The defined type `at` names.
    #[must_use]
    pub fn named(&self, at: NamedRef) -> Option<Named> {
        self.named_at(at).copied()
    }

    /// The defined type `at` names, where it is kept.
    #[must_use]
    pub fn named_at(&self, at: NamedRef) -> Option<&Named> {
        self.nameds.get(at.index())
    }

    /// The defined type `typ`, if it is one.
    #[must_use]
    pub fn defined(&self, typ: TypeId) -> Option<Named> {
        if let Type::Named(at) = self.get(typ) {
            self.named(at)
        } else {
            None
        }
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

    /// How many defined types there are.
    pub(crate) const fn defined_len(&self) -> usize {
        self.nameds.len()
    }

    /// Notes that a checker made the defined type at `at` and has not
    /// read the right-hand side of its declaration yet. Only such a
    /// type gets room for what is found under it: a store without
    /// one, which is most, allocates nothing for it.
    pub(crate) fn await_under(&mut self, at: NamedRef) {
        self.unders.resize_with(self.nameds.len(), Late::default);
        if let Some(late) = self.unders.get(at.index()) {
            late.0.store(Late::AWAITED, Ordering::Relaxed);
        }
    }

    /// Makes room for what the aliases so far are found to stand for:
    /// for the alias of a checker that was added last.
    pub(crate) fn await_actual(&mut self) {
        self.actuals.resize_with(self.aliases.len(), Late::default);
    }

    /// Whether the defined type at `at` is one of a checker that nothing
    /// was found under yet.
    pub(crate) fn awaits_under(&self, at: NamedRef) -> bool {
        self.unders.get(at.index()).is_some_and(Late::is_awaited)
    }

    /// Notes that Go's checker does not come back from where a check
    /// is: it was asked what is under a type whose declaration it has
    /// not read to its end, where Go panics, or under names that lead
    /// back to themselves, where Go never ends, or a checker met
    /// another of Go's panics.
    pub fn stick(&self) {
        self.stuck.store(true, Ordering::Relaxed);
    }

    /// Whether a question was asked of these types that Go's checker
    /// panics for or never ends on. The answers since then are this
    /// crate's own.
    #[must_use]
    pub fn stuck(&self) -> bool {
        self.stuck.load(Ordering::Relaxed)
    }

    /// The underlying type that was found for the defined type at `at`
    /// when it was asked for.
    pub(crate) fn late_under(&self, at: NamedRef) -> Option<TypeId> {
        self.unders.get(at.index())?.get()
    }

    /// Keeps the underlying type found for the defined type at `at`.
    pub(crate) fn keep_under(&self, at: NamedRef, under: TypeId) {
        if let Some(late) = self.unders.get(at.index()) {
            late.set(under);
        }
    }

    /// The type that was found for the alias at `at` when it was asked
    /// for.
    pub(crate) fn late_actual(&self, at: AliasRef) -> Option<TypeId> {
        self.actuals.get(at.index())?.get()
    }

    /// Keeps the type found for the alias at `at`.
    pub(crate) fn keep_actual(&self, at: AliasRef, actual: TypeId) {
        if let Some(late) = self.actuals.get(at.index()) {
            late.set(actual);
        }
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

    /// Adds the struct type of `fields` with `tags`, without asking
    /// whether two fields have one name: what Go's checker makes once
    /// it has refused such fields itself. A tag without a field is
    /// left out, as Go's `Struct.Tag` never reads it.
    pub fn struct_of(&mut self, fields: &[ObjId], tags: &[Name]) -> TypeId {
        let fields = append(&mut self.pools.objs, fields);
        let tags = if tags.iter().all(|&tag| tag == Name::EMPTY) {
            0
        } else {
            let mut all = tags.to_vec();
            all.resize(fields.len(), Name::EMPTY);
            let list = append(&mut self.pools.tags, &all);
            list.first()
                .checked_add(1)
                .filter(|_| !list.is_empty())
                .unwrap_or_default()
        };
        self.push(Type::Struct(Struct { fields, tags }))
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
