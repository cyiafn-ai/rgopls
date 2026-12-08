//! Where names are declared: Go's `Scope`.

use std::collections::HashMap;
use std::collections::hash_map::Entry as Slot;

use gosyntax::ast::Pos;

use crate::id::{ObjId, ScopeId};
use crate::names::{BuildMix, Name};

/// A scope: a parent, children, and the objects declared in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    /// The scope around this one.
    parent: Option<ScopeId>,
    /// Where the scope starts and where it ends.
    extent: [Pos; 2],
    /// Whether it is the scope of a function.
    is_func: bool,
    /// How many objects are declared in it.
    len: u32,
    /// The first scope inside it.
    first_child: Option<ScopeId>,
    /// The last scope inside it.
    last_child: Option<ScopeId>,
    /// The next scope with the same parent.
    next: Option<ScopeId>,
    /// The entry of the first object declared in it, plus one.
    first_entry: u32,
    /// The entry of the last object declared in it, plus one.
    last_entry: u32,
}

impl Scope {
    /// The scope around this one.
    #[must_use]
    pub const fn parent(&self) -> Option<ScopeId> {
        self.parent
    }

    /// Where the scope starts.
    #[must_use]
    pub const fn pos(&self) -> Pos {
        let [pos, _] = self.extent;
        pos
    }

    /// Where the scope ends.
    #[must_use]
    pub const fn end(&self) -> Pos {
        let [_, end] = self.extent;
        end
    }

    /// Whether it is the scope of a function.
    #[must_use]
    pub const fn is_func(&self) -> bool {
        self.is_func
    }

    /// Whether nothing is declared in it.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// An object in a scope and the entry of the next one, plus one.
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// The object.
    obj: ObjId,
    /// The entry after it in the same scope, plus one, or zero.
    next: u32,
}

/// The scopes of a store.
///
/// The objects of all scopes are in one table, under the scope and the
/// name: a scope costs no allocation of its own. One object can be in
/// several scopes, as a dot import puts it.
#[derive(Debug, Default)]
pub struct Scopes {
    /// Every scope.
    list: Vec<Scope>,
    /// The object of a name in a scope.
    table: HashMap<u64, ObjId, BuildMix>,
    /// The objects of each scope, in the order they were declared.
    entries: Vec<Entry>,
}

/// The key of `name` in `scope`.
fn key(scope: ScopeId, name: Name) -> u64 {
    u64::from(scope.number()) << 32 | u64::from(name.number())
}

impl Scopes {
    /// The scope `id` names, if it is of this store.
    #[must_use]
    pub fn get(&self, id: ScopeId) -> Option<&Scope> {
        self.list.get(id.index())
    }

    /// Whether the arena can hold no further scope.
    #[must_use]
    pub fn is_full(&self) -> bool {
        ScopeId::at(self.list.len()).is_none() || u32::try_from(self.entries.len() + 1).is_err()
    }

    /// Adds a scope inside `parent`, as Go's `NewScope`. With `listed` the
    /// parent counts it among its children, which Go does for every
    /// parent but the universe. When the arena is full the answer is the
    /// first scope.
    pub fn push(&mut self, parent: Option<ScopeId>, extent: [Pos; 2], listed: bool) -> ScopeId {
        let Some(id) = ScopeId::at(self.list.len()) else {
            return ScopeId::FIRST;
        };
        self.list.push(Scope {
            parent,
            extent,
            is_func: false,
            len: 0,
            first_child: None,
            last_child: None,
            next: None,
            first_entry: 0,
            last_entry: 0,
        });
        if listed && let Some(parent) = parent {
            self.adopt(parent, id);
        }
        id
    }

    /// Puts `child` after the children of `parent`.
    fn adopt(&mut self, parent: ScopeId, child: ScopeId) {
        let Some(scope) = self.list.get_mut(parent.index()) else {
            return;
        };
        let last = scope.last_child.replace(child);
        if scope.first_child.is_none() {
            scope.first_child = Some(child);
        }
        if let Some(last) = last.and_then(|last| self.list.get_mut(last.index())) {
            last.next = Some(child);
        }
    }

    /// Marks `id` as the scope of a function.
    pub fn set_func(&mut self, id: ScopeId) {
        if let Some(scope) = self.list.get_mut(id.index()) {
            scope.is_func = true;
        }
    }

    /// The scopes inside `id`, in the order they were made: Go's
    /// `NumChildren` and `Child`.
    pub fn children(&self, id: ScopeId) -> impl Iterator<Item = ScopeId> + '_ {
        let first = self.get(id).and_then(|scope| scope.first_child);
        std::iter::successors(first, |&child| self.get(child)?.next)
    }

    /// How many objects are declared in `id`, as Go's `Len`.
    #[must_use]
    pub fn len(&self, id: ScopeId) -> usize {
        let len = self.get(id).map_or(0, |scope| scope.len);
        usize::try_from(len).unwrap_or(usize::MAX)
    }

    /// The objects declared in `id`, in the order they were declared.
    pub fn objects(&self, id: ScopeId) -> impl Iterator<Item = ObjId> + '_ {
        let first = self.get(id).map_or(0, |scope| scope.first_entry);
        std::iter::successors(self.entry(first), |entry| self.entry(entry.next))
            .map(|entry| entry.obj)
    }

    /// The entry of the number `number`, which is its index plus one.
    fn entry(&self, number: u32) -> Option<Entry> {
        let index = usize::try_from(number.checked_sub(1)?).ok()?;
        self.entries.get(index).copied()
    }

    /// The object declared as `name` in `id`, as Go's `Lookup`.
    #[must_use]
    pub fn lookup(&self, id: ScopeId, name: Name) -> Option<ObjId> {
        self.table.get(&key(id, name)).copied()
    }

    /// Declares `obj` as `name` in `id`. When the name is taken, nothing
    /// changes and the answer is the object that has it.
    pub fn insert(&mut self, id: ScopeId, name: Name, obj: ObjId) -> Option<ObjId> {
        let free = match self.table.entry(key(id, name)) {
            Slot::Occupied(taken) => return Some(*taken.get()),
            Slot::Vacant(free) => free,
        };
        let number = u32::try_from(self.entries.len() + 1).ok()?;
        let scope = self.list.get_mut(id.index())?;
        scope.len += 1;
        let last = std::mem::replace(&mut scope.last_entry, number);
        if scope.first_entry == 0 {
            scope.first_entry = number;
        }
        self.entries.push(Entry { obj, next: 0 });
        let before = usize::try_from(last)
            .ok()
            .and_then(|last| last.checked_sub(1));
        if let Some(entry) = before.and_then(|before| self.entries.get_mut(before)) {
            entry.next = number;
        }
        free.insert(obj);
        None
    }

    /// Whether `pos` is in the scope `id`, as Go's `Contains`.
    #[must_use]
    pub fn contains(&self, id: ScopeId, pos: Pos) -> bool {
        self.get(id)
            .is_some_and(|scope| scope.pos() <= pos && pos < scope.end())
    }
}
