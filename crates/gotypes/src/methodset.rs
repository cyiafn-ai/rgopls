//! The method set of a type: Go's `methodset.go`.

use crate::compare::{Compare, In};
use crate::declare::id;
use crate::embedded::{Embedded, Members, Walk, members};
use crate::id::{ObjId, PkgId, TypeId};
use crate::ids::{Ids, by_id, id_against};
use crate::lookup::{deref, embedded_type, has_ptr_recv};
use crate::methods::listed;
use crate::selection::{Selection, SelectionKind};
use crate::store::Store;
use crate::types::Type;
use crate::under::{as_defined, as_named};

/// The methods of a type, in the order of their ids as texts: Go's
/// `MethodSet`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MethodSet {
    list: Vec<Selection>,
}

impl MethodSet {
    /// The selections of the methods, in the order of Go's `At`.
    #[must_use]
    pub fn selections(&self) -> &[Selection] {
        &self.list
    }

    /// The method `name` as package `pkg` sees it, as Go's `Lookup`.
    #[must_use]
    pub fn lookup(&self, store: &Store, pkg: Option<PkgId>, name: &str) -> Option<&Selection> {
        let id = id(store, pkg, name);
        let found = self
            .list
            .binary_search_by(|selection| id_against(store, selection.obj, &id));
        self.list.get(found.ok()?)
    }
}

/// A method that may be in the set: where it was found.
#[derive(Clone, Copy)]
struct Candidate {
    obj: ObjId,
    /// The place in the walk of the type that has it.
    at: usize,
    /// Its index in that type.
    index: u32,
    indirect: bool,
}

/// What an id that was met names.
#[derive(Clone, Copy)]
enum State {
    /// Nothing yet.
    Unset,
    /// More than one thing, a field, or a method that a value of the
    /// type does not have: Go's nil entry.
    Collision,
    /// This method.
    Method(Candidate),
}

/// For how many ids a [`Table`] has room before it grows.
const ROOM: usize = 16;

/// What the walk has gathered: Go's `base`, and its `mset` and `fset`
/// of the depth that is looked at.
///
/// Go keeps the methods and the fields of a depth apart and joins them
/// into the set when the depth ends. One state for each id does the
/// same: what an id names is decided at the first depth that has it,
/// and at that depth a field, a second method and a method that needs
/// a pointer each leave nothing.
struct Table {
    ids: Ids,
    /// What each id names, by the place of the id.
    slots: Vec<State>,
    /// How many ids the depths above had. Those are decided.
    settled: usize,
}

impl Table {
    /// What the id of `obj` names, if this depth decides it.
    fn slot(&mut self, store: &Store, obj: ObjId) -> Option<&mut State> {
        let place = self.ids.place(store, store.objects.get(obj));
        if place < self.settled {
            return None;
        }
        if place == self.slots.len() {
            self.slots.push(State::Unset);
        }
        self.slots.get_mut(place)
    }

    /// Takes a method of the depth, as Go's `addOne`: it counts if its
    /// id is new, its type is embedded once, and a value of the type
    /// has it.
    fn add(&mut self, store: &Store, method: Candidate, multiples: bool) {
        let object = store.objects.get(method.obj);
        let by_pointer = object.is_some_and(|object| has_ptr_recv(store, object));
        if let Some(slot) = self.slot(store, method.obj) {
            let first = matches!(slot, State::Unset);
            *slot = if !multiples && first && (method.indirect || !by_pointer) {
                State::Method(method)
            } else {
                State::Collision
            };
        }
    }

    /// Takes a field of the depth.
    fn field(&mut self, store: &Store, field: ObjId) {
        if let Some(slot) = self.slot(store, field) {
            *slot = State::Collision;
        }
    }
}

/// Gathers the methods and the fields of the type at one place of the
/// walk, and puts what it embeds on the next depth.
fn gather(cx: &mut Compare<'_>, walk: &mut Walk, at: usize, table: &mut Table) {
    let store = cx.store();
    let &Embedded {
        typ,
        indirect,
        multiples,
    } = walk.get(at);
    let Some(typ) = typ else {
        // Go asks an embedded field without a type for its methods.
        cx.fail();
        return;
    };
    let candidate = |obj: ObjId, index: u32, indirect: bool| Candidate {
        obj,
        at,
        index,
        indirect,
    };
    if let Some((plain, named)) = as_defined(store, typ) {
        if !walk.enter(store, (plain, named)) {
            return;
        }
        for (index, &method) in (0..).zip(&*listed(cx, (plain, named))) {
            table.add(store, candidate(method, index, indirect), multiples);
        }
    }
    match members(cx, typ) {
        Members::Fields(fields) => {
            for (index, &field) in (0..).zip(fields) {
                table.field(store, field);
                if let Some(typ) = embedded_type(store, field) {
                    walk.embed(at, index, typ);
                }
            }
        }
        Members::Methods(interface, env) => {
            let set = cx.interface_set(interface, env);
            for (index, method) in (0..).zip(&set.methods) {
                table.add(store, candidate(method.obj, index, true), multiples);
            }
        }
        Members::Neither => {}
    }
}

/// Go's `NewMethodSet`, for a question that is being asked.
pub fn methods_of(cx: &mut Compare<'_>, typ: TypeId) -> MethodSet {
    let store = cx.store();
    let is_pointer = |typ| {
        let under = cx.under(In::plain(typ));
        under.is_some_and(|under| matches!(store.types.get(under.typ), Type::Pointer(_)))
    };
    // A defined pointer type has no methods, and neither has a pointer
    // to an interface.
    if as_named(store, typ).is_some() && is_pointer(typ) {
        return MethodSet::default();
    }
    let (base, pointer) = deref(store, typ);
    if pointer && cx.interface(In::plain(base)).is_some() {
        return MethodSet::default();
    }
    walked(cx, typ, (base, pointer))
}

/// The methods found from `base`, or from a pointer to it with
/// `pointer`, for a method set of `recv`.
fn walked(cx: &mut Compare<'_>, recv: TypeId, (base, pointer): (TypeId, bool)) -> MethodSet {
    let store = cx.store();
    let mut walk = Walk::new(base, pointer);
    let mut table = Table {
        ids: Ids::with_room(ROOM),
        slots: Vec::with_capacity(ROOM),
        settled: 0,
    };
    loop {
        for at in walk.level() {
            gather(cx, &mut walk, at, &mut table);
        }
        table.settled = table.slots.len();
        if !walk.descend(store) {
            break;
        }
    }
    let mut list = Vec::with_capacity(table.slots.len());
    list.extend(table.slots.iter().filter_map(|slot| {
        let State::Method(method) = *slot else {
            return None;
        };
        Some(Selection {
            kind: SelectionKind::MethodVal,
            recv,
            obj: method.obj,
            index: walk.path(method.at, method.index),
            indirect: method.indirect,
        })
    }));
    list.sort_by(|a, b| by_id(store, a.obj, b.obj));
    MethodSet { list }
}

/// The method set of `typ`, as Go's `NewMethodSet`: the methods that a
/// value of the type can be asked for, its own and those of what it
/// embeds.
#[must_use]
pub fn method_set(store: &Store, typ: TypeId) -> MethodSet {
    methods_of(&mut Compare::new(store), typ)
}

/// The method set of a pointer to `typ`, as Go's
/// `NewMethodSet(NewPointer(typ))`, without a pointer type in a store
/// that is shared: its selections name `typ` as their receiver.
#[must_use]
pub fn pointer_method_set(store: &Store, typ: TypeId) -> MethodSet {
    let mut cx = Compare::new(store);
    if cx.interface(In::plain(typ)).is_some() {
        return MethodSet::default();
    }
    walked(&mut cx, typ, (typ, true))
}
