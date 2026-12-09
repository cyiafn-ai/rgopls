//! The items something is inside or has met, to find one again: the
//! types a writer is inside, the types a comparison went through, the
//! ids of a list of methods.

use std::collections::HashMap;
use std::hash::Hash;

use crate::id::TypeId;
use crate::names::BuildMix;

/// The items that were entered, to find one again.
#[derive(Debug)]
pub struct Nesting<T = TypeId> {
    /// The items, outermost first.
    list: Vec<T>,
    /// Where each item is in the list first, once there are too many to
    /// search the list.
    places: HashMap<T, usize, BuildMix>,
}

/// Up to how many items the list of a [`Nesting`] is searched.
const SHORT: usize = 32;

impl<T> Default for Nesting<T> {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            places: HashMap::default(),
        }
    }
}

impl<T: Copy + Eq + Hash> Nesting<T> {
    /// A nesting with room for `room` items.
    pub fn with_room(room: usize) -> Self {
        Self {
            list: Vec::with_capacity(room),
            places: HashMap::default(),
        }
    }

    /// Whether `item` was entered and not left.
    pub fn has(&self, item: T) -> bool {
        if self.list.len() <= SHORT {
            self.list.contains(&item)
        } else {
            self.places.contains_key(&item)
        }
    }

    /// Where `item` is among the items, if it was entered. Asking only
    /// [`Nesting::has`] is cheaper.
    pub fn position(&self, item: T) -> Option<usize> {
        if self.list.len() <= SHORT {
            self.list.iter().position(|&entered| entered == item)
        } else {
            self.places.get(&item).copied()
        }
    }

    /// Enters `item`.
    pub fn push(&mut self, item: T) {
        let place = self.list.len();
        self.list.push(item);
        if place >= SHORT {
            self.keep(item, place);
        }
    }

    /// Keeps the place of an item of a list that is too long to search,
    /// and of all of them when it becomes so. Kept out of
    /// [`Nesting::push`], which is short without it.
    #[inline(never)]
    fn keep(&mut self, item: T, place: usize) {
        if place == SHORT {
            let all = self.list.iter().enumerate();
            self.places.extend(all.map(|(at, &entered)| (entered, at)));
        } else {
            self.places.insert(item, place);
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

    /// Leaves every item, and keeps the room.
    pub fn clear(&mut self) {
        self.list.clear();
        self.places.clear();
    }

    /// Leaves the item that was entered last.
    pub fn pop(&mut self) {
        if let Some(item) = self.list.pop()
            && self.list.len() >= SHORT
        {
            self.places.remove(&item);
        }
    }
}
