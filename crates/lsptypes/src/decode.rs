//! Go's `json.Unmarshal` into the types of the table.
//!
//! The rules are those of Go 1.27's `encoding/json`, which gopls v0.24.0
//! is built with: a member is matched by its name and else without
//! regard to case, `null` leaves everything but a pointer, slice, map
//! or `any` as it was, a member that comes twice is read twice into
//! the same place, and the first value that does not fit is the error.
//! Go reads on after such a value, and so does this: what comes later
//! can still make gopls panic.

use std::mem;

use json::{Context, Cursor, Shape as Found};

use crate::fault::{Failure, Fault};
use crate::schema::{Field, Shape, Type, TypeId, fields};
use crate::special;
use crate::tree::{Entry, Slot, Tree};

/// Decodes `params`, the parameters of a request, into the type `kind`
/// as gopls does: absent parameters leave the zero value, and so does
/// `null`, as it does for every struct.
///
/// `params` must be the text of one JSON value with no white space
/// around it, which is what a message holds.
///
/// # Errors
///
/// Returns Go's error for the first value that does not fit, or that
/// gopls panics.
pub fn decode(kind: TypeId, params: &[u8]) -> Result<Tree<'_>, Failure> {
    let mut decoder = Decoder::new(kind, params);
    if params.is_empty() {
        return Ok(decoder.tree);
    }
    let read = decoder.value(kind, 0, 0);
    let read = read.and_then(|()| Ok(decoder.cursor.end()?));
    match read.err().or_else(|| decoder.fault.take()) {
        None => Ok(decoder.tree),
        Some(fault) => Err(fault.failure(kind.get().short())),
    }
}

/// One step of the way to a value: a member of an object or an element
/// of an array.
#[derive(Clone, Copy)]
pub enum Step<'s> {
    /// The member with this name.
    Name(&'s str),
    /// The element with this index.
    Index(usize),
}

/// How much of a tree there is. A union returns to it when an
/// alternative did not fit.
#[derive(Clone, Copy)]
pub struct Mark {
    slots: usize,
    lists: usize,
    entries: usize,
    pending: usize,
}

/// A decode under way.
pub struct Decoder<'a> {
    /// Where the reading is.
    pub cursor: Cursor<'a>,
    /// What is decoded so far.
    pub tree: Tree<'a>,
    /// The places of the elements of the slices that are being read,
    /// the innermost slice last.
    pub pending: Vec<usize>,
    /// The first value that did not fit, in the `json.Unmarshal` that
    /// is under way. An `Err` is only what ends the decode at once: a
    /// panic.
    pub fault: Option<Fault>,
}

impl<'a> Decoder<'a> {
    fn new(kind: TypeId, text: &'a [u8]) -> Self {
        Self {
            cursor: Cursor::new(text),
            tree: Tree::new(kind),
            pending: Vec::new(),
            fault: None,
        }
    }

    /// Reads the next value into the place `at`, which holds a value of
    /// the type `kind`, inside `depth` open containers.
    pub(crate) fn value(&mut self, kind: TypeId, at: usize, depth: usize) -> Result<(), Fault> {
        let found = self.found()?;
        let into = kind.get();
        match into.shape {
            Shape::Any => special::any(self, at, depth),
            Shape::Raw => {
                let text = json::raw(&mut self.cursor, depth)?;
                self.set(at, Slot::Raw(text));
                Ok(())
            }
            Shape::Union(places) => special::union(self, places, at, depth),
            Shape::Change(places) => special::change(self, places, at, depth),
            Shape::Replace(places) => special::replace(self, places, at, depth),
            Shape::Pointer(to) if found != Found::Null => self.value(to, at, depth),
            Shape::Pointer(_) | Shape::Slice(_) | Shape::Map(..) | Shape::Struct(_) => {
                self.container(into, found, at, depth)
            }
            Shape::Bool
            | Shape::Text
            | Shape::Int32
            | Shape::Uint32
            | Shape::Float64
            | Shape::Uri
            | Shape::Time => self.scalar(into, found, at, depth),
        }
    }

    /// Notes `fault` as the error of the decode, unless a value before
    /// this one did not fit either.
    pub(crate) fn refuse(&mut self, fault: Fault) {
        if self.fault.is_none() {
            self.fault = Some(fault);
        }
    }

    /// Reads what is behind `step` with `read`. If the first value that
    /// does not fit is in there, the step is added to the way to it.
    pub(crate) fn inside<F>(&mut self, step: Step<'_>, read: F) -> Result<(), Fault>
    where
        F: FnOnce(&mut Self) -> Result<(), Fault>,
    {
        let before = self.fault.is_some();
        read(self)?;
        if !before {
            self.fault = self.fault.take().map(|fault| match step {
                Step::Name(name) => fault.under(name),
                Step::Index(index) => fault.at(index),
            });
        }
        Ok(())
    }

    /// Reads `null`, an array or an object into a pointer, a slice, a
    /// map or a struct.
    fn container(
        &mut self,
        into: &'static Type,
        found: Found,
        at: usize,
        depth: usize,
    ) -> Result<(), Fault> {
        match (into.shape, found) {
            // A struct stays as it is, the others become nil.
            (Shape::Struct(_), Found::Null) => self.null(),
            (_, Found::Null) => {
                self.set(at, Slot::Zero);
                self.null()
            }
            (Shape::Slice(of), Found::Array) => self.list(of, at, depth),
            (Shape::Map(key, value), Found::Object) => self.map((key, value), at, depth),
            (Shape::Struct(places), Found::Object) => {
                let first = self.record(places.len(), at);
                self.members(places, first, depth)
            }
            _ => self.misfit(Fault::mismatch(found, into.name), depth),
        }
    }

    /// Notes that the next value does not fit, and reads past it.
    fn misfit(&mut self, fault: Fault, depth: usize) -> Result<(), Fault> {
        self.refuse(fault);
        self.skip(depth)
    }

    /// Reads the next value into a `bool`, a string, a number or a URI.
    fn scalar(
        &mut self,
        into: &'static Type,
        found: Found,
        at: usize,
        depth: usize,
    ) -> Result<(), Fault> {
        let slot = match (into.shape, found) {
            (_, Found::Null) => return self.null(),
            (Shape::Bool, Found::Bool) => {
                let truth = self.cursor.peek_after_space() == Some(b't');
                self.cursor.literal(if truth { "true" } else { "false" })?;
                Ok(Slot::Bool(truth))
            }
            (Shape::Text, Found::String) => Ok(Slot::Text(self.cursor.string()?)),
            (Shape::Uri, Found::String) => special::uri(self.cursor.string()?).map(Slot::Text),
            (Shape::Time, Found::String) => special::time(self.cursor.string()?).map(Slot::Text),
            (Shape::Int32 | Shape::Uint32 | Shape::Float64, Found::Number) => {
                number(into, self.cursor.number()?)
            }
            (Shape::Uri, _) => {
                return self.misfit(Fault::mismatch(found, into.name).text_only(), depth);
            }
            _ => return self.misfit(Fault::mismatch(found, into.name), depth),
        };
        match slot {
            Ok(slot) => self.set(at, slot),
            Err(fault) => self.refuse(fault),
        }
        Ok(())
    }

    /// Reads an array into the slice of `of` at `at`. Go reads each
    /// element into the element that was there before, also beyond the
    /// length the slice had, and an empty array forgets them all.
    fn list(&mut self, of: TypeId, at: usize, depth: usize) -> Result<(), Fault> {
        let (old, held) = if let Slot::List { first, cap, .. } = *self.tree.slot(at) {
            (first, cap)
        } else {
            (0, 0)
        };
        if self.cursor.open(depth, b']')? {
            self.set(at, EMPTY_LIST);
            return Ok(());
        }
        let start = self.pending.len();
        let mut len = 0;
        loop {
            let before = self.tree.lists.get(old + len).filter(|_| len < held);
            let item = before.copied().unwrap_or_else(|| self.fresh());
            self.pending.push(item);
            self.inside(Step::Index(len), |decoder| {
                decoder.value(of, item, depth + 1)
            })?;
            len += 1;
            if self.cursor.separator(b']', Context::AfterElement)? {
                break;
            }
        }
        let first = self.tree.lists.len();
        self.tree.lists.extend(self.pending.drain(start..));
        // What the array did not reach stays behind the length.
        let rest = self.tree.lists.get(old + len..old + held);
        let rest = rest.unwrap_or_default().to_vec();
        self.tree.lists.extend(rest);
        let cap = held.max(len);
        self.set(at, Slot::List { first, len, cap });
        Ok(())
    }

    /// Reads an object into the map at `at`, whose keys and values have
    /// the types `kinds`. A key that the map has gets a new value.
    fn map(&mut self, kinds: (TypeId, TypeId), at: usize, depth: usize) -> Result<(), Fault> {
        let mut entries: Vec<Entry<'a>> = if let Slot::Map { first, len } = *self.tree.slot(at) {
            self.tree.entries.get(first..first + len)
        } else {
            None
        }
        .unwrap_or_default()
        .to_vec();
        let mut more = !self.cursor.open(depth, b'}')?;
        while more {
            let name = self.cursor.key()?;
            let key = if kinds.0.shape() == Shape::Uri {
                special::uri(name.clone())
            } else {
                Ok(name.clone())
            };
            match key {
                Ok(key) => {
                    let value = self.fresh();
                    let step = Step::Name(&name);
                    self.inside(step, |decoder| decoder.value(kinds.1, value, depth + 1))?;
                    match entries.iter_mut().find(|entry| entry.key == key) {
                        Some(entry) => entry.at = value,
                        None => entries.push(Entry { key, at: value }),
                    }
                }
                // Go leaves the entry out.
                Err(fault) => self.misfit(fault, depth + 1)?,
            }
            more = !self.cursor.separator(b'}', Context::AfterPair)?;
        }
        let (first, len) = (self.tree.entries.len(), entries.len());
        self.tree.entries.append(&mut entries);
        self.set(at, Slot::Map { first, len });
        Ok(())
    }

    /// Reads an object into the fields at the places `places` of the
    /// struct whose first field is at `first`. A member no field takes
    /// is left out.
    pub(crate) fn members(
        &mut self,
        places: &'static [u16],
        first: usize,
        depth: usize,
    ) -> Result<(), Fault> {
        let mut more = !self.cursor.open(depth, b'}')?;
        while more {
            let name = self.cursor.key()?;
            let step = Step::Name(&name);
            match find(places, &name) {
                Some((index, field)) => self.inside(step, |decoder| {
                    decoder.value(field.kind, first + index, depth + 1)
                })?,
                None => self.skip(depth + 1)?,
            }
            more = !self.cursor.separator(b'}', Context::AfterPair)?;
        }
        Ok(())
    }

    /// The first field of the struct of `count` fields at `at`, which
    /// is made if nothing was read into the struct before.
    pub(crate) fn record(&mut self, count: usize, at: usize) -> usize {
        if let Slot::Record(first) = *self.tree.slot(at) {
            return first;
        }
        let first = self.tree.slots.len();
        self.tree.slots.resize(first + count, Slot::Zero);
        self.set(at, Slot::Record(first));
        first
    }

    /// Reads the value `text` into the place `at` of the type `kind`,
    /// as a decoding method does that calls `json.Unmarshal`, and
    /// returns the first value in it that did not fit, if there is one.
    pub(crate) fn nested(
        &mut self,
        kind: TypeId,
        text: &'a [u8],
        at: usize,
    ) -> Result<Option<Fault>, Fault> {
        self.apart(|decoder| {
            let outer = mem::replace(&mut decoder.cursor, Cursor::new(text));
            let read = decoder.value(kind, at, 0);
            let read = read.and_then(|()| Ok(decoder.cursor.end()?));
            decoder.cursor = outer;
            read
        })
    }

    /// Runs `read` as a `json.Unmarshal` of its own, and returns the
    /// first value in it that did not fit, if there is one.
    pub(crate) fn apart<F>(&mut self, read: F) -> Result<Option<Fault>, Fault>
    where
        F: FnOnce(&mut Self) -> Result<(), Fault>,
    {
        let outer = self.fault.take();
        let read = read(self);
        let inner = mem::replace(&mut self.fault, outer);
        read.map(|()| inner)
    }

    /// What kind of value comes next.
    pub(crate) fn found(&mut self) -> Result<Found, Fault> {
        let next = self.cursor.peek_after_space();
        let found = next.and_then(Found::starting);
        found.ok_or_else(|| self.cursor.invalid(Context::BeginValue).into())
    }

    /// Reads the next value, inside `depth` open containers, and
    /// forgets it.
    pub(crate) fn skip(&mut self, depth: usize) -> Result<(), Fault> {
        json::raw(&mut self.cursor, depth)?;
        Ok(())
    }

    /// Reads `null`.
    fn null(&mut self) -> Result<(), Fault> {
        Ok(self.cursor.literal("null")?)
    }

    /// Puts `slot` at the place `at`.
    pub(crate) fn set(&mut self, at: usize, slot: Slot<'a>) {
        if let Some(place) = self.tree.slots.get_mut(at) {
            *place = slot;
        }
    }

    /// A new place.
    pub(crate) fn fresh(&mut self) -> usize {
        self.tree.slots.push(Slot::Zero);
        self.tree.slots.len() - 1
    }

    /// How much of the tree there is now.
    pub(crate) const fn mark(&self) -> Mark {
        Mark {
            slots: self.tree.slots.len(),
            lists: self.tree.lists.len(),
            entries: self.tree.entries.len(),
            pending: self.pending.len(),
        }
    }

    /// Forgets what was made since `mark`.
    pub(crate) fn rewind(&mut self, mark: Mark) {
        self.tree.slots.truncate(mark.slots);
        self.tree.lists.truncate(mark.lists);
        self.tree.entries.truncate(mark.entries);
        self.pending.truncate(mark.pending);
    }
}

/// A slice that is not nil and has no elements.
const EMPTY_LIST: Slot<'static> = Slot::List {
    first: 0,
    len: 0,
    cap: 0,
};

/// The number with the text `literal` as the type `into` holds it.
fn number(into: &'static Type, literal: &str) -> Result<Slot<'static>, Fault> {
    let slot = if into.shape == Shape::Int32 {
        literal.parse::<i32>().ok().map(i64::from).map(Slot::Int)
    } else if into.shape == Shape::Uint32 {
        literal.parse::<u32>().ok().map(i64::from).map(Slot::Int)
    } else {
        finite(literal).map(Slot::Float)
    };
    slot.ok_or_else(|| Fault::number(literal, into.name))
}

/// The float with the text `literal`, unless it is beyond what a
/// `float64` holds: Go refuses that.
pub fn finite(literal: &str) -> Option<f64> {
    literal.parse().ok().filter(|float: &f64| float.is_finite())
}

/// The field among those at `places` that Go reads the member `name`
/// into, and which one it is: the field with that name, or else the
/// first whose name differs by case only.
///
/// No struct of the table has two fields that differ by case only,
/// which a test holds, so the second search alone would find the same
/// field. The first is there because almost every member is spelled as
/// its field is, and comparing bytes is the cheapest way to find it.
pub fn find(places: &'static [u16], name: &str) -> Option<(usize, &'static Field)> {
    let exact = fields(places).position(|field| field.name == name);
    let index =
        exact.or_else(|| fields(places).position(|field| json::is_field(name, field.name)))?;
    Some((index, fields(places).nth(index)?))
}
