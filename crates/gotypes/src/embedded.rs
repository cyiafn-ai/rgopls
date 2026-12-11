//! The walk through the embedded fields of a type, one depth after the
//! other, that the lookup of a field or method and the method set
//! share: Go's `embeddedType`, `consolidateMultiples` and
//! `instanceLookup`.

use std::ops::Range;

use crate::compare::{Compare, Env, In};
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::identical::identical;
use crate::path::Path;
use crate::store::Store;
use crate::types::{Named, Type};

/// What the underlying type of a type on a walk has.
pub enum Members<'s> {
    /// The fields of a struct.
    Fields(&'s [ObjId]),
    /// The methods of the type set of this interface, read in this
    /// environment.
    Methods(IfaceRef, Env),
    /// No field and no method.
    Neither,
}

/// What the underlying type of `typ` has.
pub fn members<'s>(cx: &Compare<'s>, typ: TypeId) -> Members<'s> {
    let store = cx.store();
    let Some(under) = cx.under(In::plain(typ)) else {
        return Members::Neither;
    };
    let node = store.types.get(under.typ);
    if let Type::Struct(strukt) = node {
        Members::Fields(strukt.fields.of(&store.types.pools().objs))
    } else if let Type::Interface(interface) = node {
        Members::Methods(interface, under.env)
    } else {
        Members::Neither
    }
}

/// The type of an embedded field without the pointer it is, and whether
/// it was one. The type is None for a field without a type.
pub type Pointee = (Option<TypeId>, bool);

/// A type that is met on the walk: Go's `embeddedType` without its
/// list of indices.
#[derive(Clone, Copy)]
pub struct Embedded {
    /// The type. None for an embedded field without a type.
    pub typ: Option<TypeId>,
    /// Whether there was a pointer on the way to this type.
    pub indirect: bool,
    /// Whether the type is embedded more than once at this depth.
    pub multiples: bool,
}

/// A type below the one a walk starts from, and the field that embeds
/// it.
struct Deeper {
    embedded: Embedded,
    /// The place of the type whose field this is.
    from: usize,
    /// The index of that field.
    field: u32,
}

/// The defined types a walk went into: three without memory of their
/// own, as Go has it.
#[derive(Default)]
struct Seen {
    few: [Option<TypeId>; 3],
    more: Vec<TypeId>,
}

impl Seen {
    /// Whether an instance that is identical to `instance` was entered.
    #[inline(never)]
    fn has_identical(&self, store: &Store, instance: TypeId) -> bool {
        let same = |&earlier: &TypeId| identical(store, earlier, instance);
        self.few.iter().flatten().any(same) || self.more.iter().any(same)
    }
}

/// The place among `earlier` of the type `typ`, or else of one that is
/// identical to it, as Go's `lookupType`. Two fields without a type are
/// one too.
fn same_as(store: &Store, earlier: &[Deeper], typ: Option<TypeId>) -> Option<usize> {
    let same = earlier
        .iter()
        .position(|earlier| earlier.embedded.typ == typ);
    same.or_else(|| {
        let typ = typ?;
        earlier.iter().position(|earlier| {
            let earlier = earlier.embedded.typ;
            earlier.is_some_and(|earlier| identical(store, earlier, typ))
        })
    })
}

/// A walk through a type and what it embeds, one depth at a time.
///
/// A type has a place: 0 for the type the walk starts from, and the
/// others in the order they were met. The way to a type is kept as the
/// place it was embedded from, so no list of indices is made for a
/// type that leads nowhere.
pub struct Walk {
    root: Embedded,
    /// The types at the places from 1 on.
    deeper: Vec<Deeper>,
    /// The places of the depth that is looked at.
    level: Range<usize>,
    /// How many depths the walk went down.
    depth: usize,
    seen: Seen,
}

impl Walk {
    /// A walk from `typ`, which was behind a pointer if `indirect`.
    pub fn new(typ: TypeId, indirect: bool) -> Self {
        let root = Embedded {
            typ: Some(typ),
            indirect,
            multiples: false,
        };
        Self {
            root,
            deeper: Vec::new(),
            level: 0..1,
            depth: 0,
            seen: Seen::default(),
        }
    }

    /// The places of the depth that is looked at.
    pub fn level(&self) -> Range<usize> {
        self.level.clone()
    }

    /// The type at a place.
    pub fn get(&self, at: usize) -> &Embedded {
        self.below(at).map_or(&self.root, |deeper| &deeper.embedded)
    }

    /// The type at a place below the one the walk starts from.
    fn below(&self, at: usize) -> Option<&Deeper> {
        self.deeper.get(at.checked_sub(1)?)
    }

    /// Enters the defined type `typ` and says whether the walk was not
    /// in it before, or in one that is identical: two instances of one
    /// type with identical type arguments are one type.
    pub fn enter(&mut self, store: &Store, (typ, named): (TypeId, &Named)) -> bool {
        let seen = &mut self.seen;
        if seen.few.contains(&Some(typ)) || seen.more.contains(&typ) {
            return false;
        }
        if named.inst.is_some() && seen.has_identical(store, typ) {
            return false;
        }
        match seen.few.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => *slot = Some(typ),
            None => seen.more.push(typ),
        }
        true
    }

    /// Puts the type of the embedded field `field` of the type at
    /// `from` on the next depth, behind a pointer or not.
    pub fn embed(&mut self, from: usize, field: u32, typ: Pointee) {
        let (typ, pointer) = typ;
        let parent = self.get(from);
        let embedded = Embedded {
            typ,
            indirect: parent.indirect || pointer,
            multiples: parent.multiples,
        };
        self.deeper.push(Deeper {
            embedded,
            from,
            field,
        });
    }

    /// Keeps one of the types of the next depth that are identical, and
    /// marks it as embedded more than once, as Go's
    /// `consolidateMultiples`. Go does it only when it goes down a
    /// depth, so a lookup that ends first never compares them: two
    /// interfaces are compared by their type sets, and computing one may
    /// report an error.
    fn consolidate(&mut self, store: &Store) {
        let start = self.level.end.saturating_sub(1).min(self.deeper.len());
        let mut kept = start;
        for at in start..self.deeper.len() {
            let typ = self.deeper.get(at).and_then(|deeper| deeper.embedded.typ);
            let earlier = self.deeper.get(start..kept).unwrap_or_default();
            let Some(same) = same_as(store, earlier, typ) else {
                self.deeper.swap(kept, at);
                kept += 1;
                continue;
            };
            if let Some(earlier) = self.deeper.get_mut(start + same) {
                earlier.embedded.multiples = true;
            }
        }
        self.deeper.truncate(kept);
    }

    /// Goes one depth down and says whether there is a type.
    ///
    /// A walk enters a defined type once, so it goes on without end
    /// only through struct types without a name that embed each other
    /// by the names of aliases. Go reports most such rings as a cycle
    /// and never comes back from a lookup in the others. A way of more
    /// types than there are has one of them twice, and below the second
    /// time only types without a name are new, so a walk that is twice
    /// as deep as there are types is in such a ring: it ends here, and
    /// the types are noted as stuck.
    pub fn descend(&mut self, store: &Store) -> bool {
        self.consolidate(store);
        self.level = self.level.end..self.deeper.len() + 1;
        self.depth += 1;
        if self.depth > store.types.len().saturating_mul(2).saturating_add(2) {
            store.types.stick();
            return false;
        }
        !self.level.is_empty()
    }

    /// The types from the one at a place up to the one below the start
    /// of the walk, each with the field that embeds it.
    fn way(&self, at: usize) -> impl Iterator<Item = &Deeper> {
        let mut next = self.below(at);
        std::iter::from_fn(move || {
            let deeper = next?;
            next = self.below(deeper.from);
            Some(deeper)
        })
    }

    /// The way to the field or method `last` of the type at a place.
    pub fn path(&self, at: usize, last: u32) -> Path {
        Path::filled(self.way(at).count() + 1, |indices| {
            let mut rest = indices.iter_mut().rev();
            if let Some(end) = rest.next() {
                *end = last;
            }
            for (index, deeper) in rest.zip(self.way(at)) {
                *index = deeper.field;
            }
        })
    }
}
