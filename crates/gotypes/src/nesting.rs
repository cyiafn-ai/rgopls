//! The types a writer is inside, to find a type inside itself.

use std::collections::HashSet;

use crate::id::TypeId;
use crate::names::BuildMix;

/// The types that are being written, to find a type inside itself.
#[derive(Default)]
pub struct Nesting {
    /// The types, outermost first.
    list: Vec<TypeId>,
    /// The same types, once there are too many to search the list.
    set: HashSet<TypeId, BuildMix>,
}

/// Up to how many types the list of a [`Nesting`] is searched.
const SHORT: usize = 32;

impl Nesting {
    /// Whether `typ` is being written.
    pub fn has(&self, typ: TypeId) -> bool {
        if self.list.len() <= SHORT {
            self.list.contains(&typ)
        } else {
            self.set.contains(&typ)
        }
    }

    /// Enters `typ`.
    pub fn push(&mut self, typ: TypeId) {
        self.list.push(typ);
        if self.list.len() == SHORT + 1 {
            self.set.extend(self.list.iter().copied());
        } else if self.list.len() > SHORT {
            self.set.insert(typ);
        }
    }

    /// Leaves the type that was entered last.
    pub fn pop(&mut self) {
        if let Some(typ) = self.list.pop()
            && self.list.len() >= SHORT
        {
            self.set.remove(&typ);
        }
    }
}
