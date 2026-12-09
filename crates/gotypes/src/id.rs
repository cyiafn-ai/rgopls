//! How one part of a [`Store`](crate::Store) names another: 4-byte ids.

use std::marker::PhantomData;
use std::num::NonZeroU32;

/// Declares an id: the index of an item in its arena plus one, so that an
/// `Option` of the id is 4 bytes too.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(NonZeroU32);

        impl $name {
            /// The id of the first item of an arena.
            pub const FIRST: Self = Self(NonZeroU32::MIN);

            /// The id of the item at `index`, if an id can carry it.
            #[must_use]
            pub fn at(index: usize) -> Option<Self> {
                let number = u32::try_from(index).ok()?.checked_add(1)?;
                NonZeroU32::new(number).map(Self)
            }

            /// The index of the item in its arena.
            #[must_use]
            pub fn index(self) -> usize {
                usize::try_from(self.0.get() - 1).unwrap_or(usize::MAX)
            }

            /// The id as a number, which is never zero.
            #[must_use]
            pub const fn number(self) -> u32 {
                self.0.get()
            }

            /// The id of the item at `index`, counted from zero, or the
            /// first id when the index is past what an id can carry.
            #[must_use]
            pub const fn fixed(index: u32) -> Self {
                match NonZeroU32::new(index.wrapping_add(1)) {
                    Some(number) => Self(number),
                    None => Self::FIRST,
                }
            }
        }
    };
}

id!(
    /// A type of a [`Store`](crate::Store).
    TypeId
);
id!(
    /// An object of a [`Store`](crate::Store): what a name is declared as.
    ObjId
);
id!(
    /// A scope of a [`Store`](crate::Store).
    ScopeId
);
id!(
    /// A package of a [`Store`](crate::Store).
    PkgId
);
id!(
    /// A signature in the table of signatures of a [`Types`](crate::Types).
    SigRef
);
id!(
    /// An interface in the table of interfaces of a [`Types`](crate::Types).
    IfaceRef
);
id!(
    /// A defined type in the table of defined types of a
    /// [`Types`](crate::Types).
    NamedRef
);
id!(
    /// An alias in the table of aliases of a [`Types`](crate::Types).
    AliasRef
);
id!(
    /// The value of a constant in the table of an
    /// [`Objects`](crate::Objects).
    ConstRef
);
id!(
    /// What a defined type was instantiated from, in the table of an
    /// [`Instances`](crate::Instances).
    InstRef
);
id!(
    /// A context of an [`Instances`](crate::Instances): Go's `*Context`.
    CtxId
);

/// A run of items in a pool: what Go has a slice for. 8 bytes.
#[derive(Debug)]
pub struct List<T> {
    /// The index of the first item in the pool.
    start: u32,
    /// How many items.
    len: u32,
    /// What the pool holds.
    of: PhantomData<T>,
}

impl<T> List<T> {
    /// The list of nothing.
    pub const EMPTY: Self = Self::new(0, 0);

    /// The `len` items of a pool from `start`.
    #[must_use]
    pub const fn new(start: u32, len: u32) -> Self {
        Self {
            start,
            len,
            of: PhantomData,
        }
    }

    /// How many items the list has.
    #[must_use]
    pub fn len(self) -> usize {
        usize::try_from(self.len).unwrap_or(usize::MAX)
    }

    /// How many items the list has, as the list holds it.
    #[must_use]
    pub const fn count(self) -> u32 {
        self.len
    }

    /// The index in the pool of the first item, as the list holds it.
    #[must_use]
    pub const fn first(self) -> u32 {
        self.start
    }

    /// Whether the list has no item.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The index in the pool of the first item.
    #[must_use]
    pub fn start(self) -> usize {
        usize::try_from(self.start).unwrap_or(usize::MAX)
    }

    /// The items of the list in `pool`. A list of another pool is a list of
    /// nothing.
    #[must_use]
    pub fn of(self, pool: &[T]) -> &[T] {
        let start = self.start();
        pool.get(start..start.saturating_add(self.len()))
            .unwrap_or_default()
    }

    /// The items of the list in `pool`, to change them in place.
    pub fn of_mut(self, pool: &mut [T]) -> &mut [T] {
        let start = self.start();
        pool.get_mut(start..start.saturating_add(self.len()))
            .unwrap_or_default()
    }
}

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for List<T> {}

impl<T> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        self.start == other.start && self.len == other.len
    }
}

impl<T> Eq for List<T> {}

/// Appends `items` to `pool` and names them as a list. When the pool cannot
/// index them, nothing is appended and the list is empty.
pub fn append<T: Copy>(pool: &mut Vec<T>, items: &[T]) -> List<T> {
    let (Ok(start), Ok(len)) = (u32::try_from(pool.len()), u32::try_from(items.len())) else {
        return List::EMPTY;
    };
    if start.checked_add(len).is_none() {
        return List::EMPTY;
    }
    pool.extend_from_slice(items);
    List::new(start, len)
}

/// Appends `item` to `list` in `pool`: in place when the list ends the
/// pool, and otherwise in a copy of the list at the end of the pool.
pub fn extend<T: Copy>(pool: &mut Vec<T>, list: List<T>, item: T) -> List<T> {
    let start = list.start();
    if start + list.len() == pool.len() {
        let grown = list
            .len
            .checked_add(1)
            .filter(|_| u32::try_from(pool.len()).is_ok());
        return grown.map_or(list, |len| {
            pool.push(item);
            List::new(list.start, len)
        });
    }
    let mut items = list.of(pool).to_vec();
    items.push(item);
    append(pool, &items)
}
