//! The items something is inside or has met, to find one again: the
//! types a writer is inside, the types a comparison went through, the
//! ids of a list of methods.

use std::collections::HashSet;
use std::hash::Hash;

use crate::id::TypeId;
use crate::names::BuildMix;

/// The items that were entered, to find one again.
pub struct Nesting<T = TypeId> {
    /// The items, outermost first.
    list: Vec<T>,
    /// The same items, once there are too many to search the list.
    set: HashSet<T, BuildMix>,
}

/// Up to how many items the list of a [`Nesting`] is searched.
const SHORT: usize = 32;

impl<T> Default for Nesting<T> {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            set: HashSet::default(),
        }
    }
}

impl<T: Copy + Eq + Hash> Nesting<T> {
    /// A nesting with room for `room` items.
    pub fn with_room(room: usize) -> Self {
        Self {
            list: Vec::with_capacity(room),
            set: HashSet::default(),
        }
    }

    /// Whether `item` was entered and not left.
    pub fn has(&self, item: T) -> bool {
        if self.list.len() <= SHORT {
            self.list.contains(&item)
        } else {
            self.set.contains(&item)
        }
    }

    /// Enters `item`.
    pub fn push(&mut self, item: T) {
        self.list.push(item);
        if self.list.len() == SHORT + 1 {
            self.set.extend(self.list.iter().copied());
        } else if self.list.len() > SHORT {
            self.set.insert(item);
        }
    }

    /// The items, outermost first.
    pub fn items(&self) -> &[T] {
        &self.list
    }

    /// Enters `item` unless it is there, and says whether it was new.
    pub fn insert(&mut self, item: T) -> bool {
        let new = !self.has(item);
        if new {
            self.push(item);
        }
        new
    }

    /// Leaves the item that was entered last.
    pub fn pop(&mut self) {
        if let Some(item) = self.list.pop()
            && self.list.len() >= SHORT
        {
            self.set.remove(&item);
        }
    }
}
