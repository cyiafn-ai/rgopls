//! A decoded value, kept as Go keeps it: every place is the zero value
//! until JSON is read into it.

use std::borrow::Cow;

use crate::schema::{Field, Shape, TypeId, fields, kinds};

/// What one place holds. A struct is a run of places, one for each
/// field; a pointer is the place of what it points to.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot<'a> {
    /// Go's zero value: nothing, a nil pointer, slice, map or `any`, an
    /// empty string, a zero, `false`, a struct of zero values.
    Zero,
    /// A `bool`.
    Bool(bool),
    /// An `int32` or a `uint32`.
    Int(i64),
    /// A `float64`.
    Float(f64),
    /// A string or a URI.
    Text(Cow<'a, str>),
    /// The JSON text of an `any` or of a `json.RawMessage`.
    Raw(&'a [u8]),
    /// A struct: the place of its first field.
    Record(usize),
    /// A slice: where the places of its elements are listed, how many
    /// it has, and how many it had at most. Go reads into an element
    /// that was there before without clearing it.
    List {
        /// Where the list of places starts.
        first: usize,
        /// How many elements the slice has.
        len: usize,
        /// How many places the list has.
        cap: usize,
    },
    /// A map: where its entries start, and how many it has.
    Map {
        /// Where the entries start.
        first: usize,
        /// How many there are.
        len: usize,
    },
    /// A union: which alternative it holds, and the place of the value.
    Choice {
        /// The alternative, counted in the order Go tries them.
        alt: usize,
        /// The place of the value.
        at: usize,
    },
}

/// The zero value, for a place that was never made.
static ZERO: Slot<'static> = Slot::Zero;

/// One entry of a map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The key: a string, or a URI as gopls writes it.
    pub key: Cow<'a, str>,
    /// The place of the value.
    pub at: usize,
}

/// The parameters of a request, decoded into a Go type. Strings borrow
/// from the JSON text.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree<'a> {
    /// The type of the whole value.
    kind: TypeId,
    /// Every place. The first one is the whole value.
    pub(crate) slots: Vec<Slot<'a>>,
    /// The places of the elements of every slice.
    pub(crate) lists: Vec<usize>,
    /// The entries of every map.
    pub(crate) entries: Vec<Entry<'a>>,
}

impl<'a> Tree<'a> {
    /// The zero value of the type `kind`.
    pub(crate) fn new(kind: TypeId) -> Self {
        Self {
            kind,
            slots: vec![Slot::Zero],
            lists: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// The whole value.
    #[must_use]
    pub fn root(&self) -> Value<'_, 'a> {
        self.value(self.kind, 0)
    }

    /// The bytes of heap that the tree holds. Text it borrows is not
    /// counted.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        let owned = |text: &Cow<'_, str>| match text {
            Cow::Owned(text) => text.capacity(),
            Cow::Borrowed(_) => 0,
        };
        let texts = self.slots.iter().map(|slot| match slot {
            Slot::Text(text) => owned(text),
            Slot::Zero
            | Slot::Bool(_)
            | Slot::Int(_)
            | Slot::Float(_)
            | Slot::Raw(_)
            | Slot::Record(_)
            | Slot::List { .. }
            | Slot::Map { .. }
            | Slot::Choice { .. } => 0,
        });
        let keys = self.entries.iter().map(|entry| owned(&entry.key));
        self.slots.capacity() * size_of::<Slot<'_>>()
            + self.lists.capacity() * size_of::<usize>()
            + self.entries.capacity() * size_of::<Entry<'_>>()
            + texts.sum::<usize>()
            + keys.sum::<usize>()
    }

    /// What the place `at` holds.
    pub(crate) fn slot(&self, at: usize) -> &Slot<'a> {
        self.slots.get(at).unwrap_or(&ZERO)
    }

    /// The value of the type `kind` at the place `at`.
    fn value(&self, kind: TypeId, at: usize) -> Value<'_, 'a> {
        let slot = self.slot(at);
        Value {
            tree: self,
            kind,
            slot,
        }
    }
}

/// One value in a [`Tree`]: the whole of it, a field, an element.
///
/// A reader asks for what the type holds. Asking a value for something
/// its type does not hold gives the zero value of what was asked for.
#[derive(Clone, Copy, Debug)]
pub struct Value<'t, 'a> {
    tree: &'t Tree<'a>,
    kind: TypeId,
    slot: &'t Slot<'a>,
}

impl<'t, 'a> Value<'t, 'a> {
    /// The type of the value.
    #[must_use]
    pub const fn kind(self) -> TypeId {
        self.kind
    }

    /// Whether the value is Go's zero value as it was decoded: a nil
    /// pointer, slice, map, `any` or union, or a place that no JSON was
    /// read into.
    #[must_use]
    pub const fn is_nil(self) -> bool {
        matches!(self.slot, Slot::Zero)
    }

    /// What a pointer points to, or nothing when it is nil or the value
    /// is no pointer.
    #[must_use]
    pub fn pointee(self) -> Option<Self> {
        let Shape::Pointer(kind) = self.kind.shape() else {
            return None;
        };
        (!self.is_nil()).then_some(Self { kind, ..self })
    }

    /// The `bool`.
    #[must_use]
    pub const fn bool(self) -> bool {
        matches!(self.slot, Slot::Bool(true))
    }

    /// The `int32` or `uint32`.
    #[must_use]
    pub const fn int(self) -> i64 {
        if let Slot::Int(int) = self.slot {
            *int
        } else {
            0
        }
    }

    /// The `float64`.
    #[must_use]
    pub const fn float(self) -> f64 {
        if let Slot::Float(float) = self.slot {
            *float
        } else {
            0.0
        }
    }

    /// The string, or the URI as gopls writes it.
    #[must_use]
    pub fn text(self) -> &'t str {
        if let Slot::Text(text) = self.slot {
            text
        } else {
            ""
        }
    }

    /// The JSON text of an `any` or of a `json.RawMessage`, or nothing
    /// when it is nil.
    #[must_use]
    pub const fn raw(self) -> Option<&'a [u8]> {
        if let Slot::Raw(text) = self.slot {
            Some(*text)
        } else {
            None
        }
    }

    /// The places in the table of the fields of a struct, or of the
    /// struct a pointer points to, and the place of its first field
    /// if anything was read into it.
    fn record(self) -> (&'static [u16], Option<usize>) {
        let mut shape = self.kind.shape();
        if let Shape::Pointer(to) = shape {
            shape = to.shape();
        }
        let first = if let Slot::Record(first) = self.slot {
            Some(*first)
        } else {
            None
        };
        (shape.fields(), first)
    }

    /// The fields of a struct, or of the struct a pointer points to, in
    /// the order Go declares them.
    pub fn fields(self) -> impl ExactSizeIterator<Item = (&'static Field, Self)> {
        let (places, first) = self.record();
        fields(places).enumerate().map(move |(index, field)| {
            let slot = first.map_or(&ZERO, |first| self.tree.slot(first + index));
            let kind = field.kind;
            (field, Self { kind, slot, ..self })
        })
    }

    /// The field that is number `index` of a struct, or of the struct
    /// a pointer points to, counted from 0 in the order Go declares
    /// them. Nothing when the struct has fewer fields.
    #[must_use]
    pub fn nth(self, index: usize) -> Option<Self> {
        let (places, first) = self.record();
        let field = fields(places.get(index..=index)?).next()?;
        let slot = first.map_or(&ZERO, |first| self.tree.slot(first + index));
        let kind = field.kind;
        Some(Self { kind, slot, ..self })
    }

    /// The field that Go reads the member `name` into, if the struct
    /// has one.
    #[must_use]
    pub fn field(self, name: &str) -> Option<Self> {
        let mut fields = self.fields();
        fields.find_map(|(field, value)| (field.name == name).then_some(value))
    }

    /// The field at the end of `path`, which names a field, then a
    /// field of that one, and so on. Nothing when a name is no field.
    /// Behind a nil pointer on the way every field is Go's zero value.
    #[must_use]
    pub fn at(self, path: &[&str]) -> Option<Self> {
        path.iter().try_fold(self, |value, name| value.field(name))
    }

    /// The elements of a slice.
    pub fn items(self) -> impl ExactSizeIterator<Item = Self> {
        let (kind, places) = match (self.kind.shape(), self.slot) {
            (Shape::Slice(kind), Slot::List { first, len, .. }) => {
                let places = self.tree.lists.get(*first..*first + *len);
                (kind, places.unwrap_or_default())
            }
            _ => (self.kind, [].as_slice()),
        };
        places.iter().map(move |&at| self.tree.value(kind, at))
    }

    /// The entries of a map, in the order they were first read.
    pub fn entries(self) -> impl ExactSizeIterator<Item = (&'t str, Self)> {
        let (kind, entries) = match (self.kind.shape(), self.slot) {
            (Shape::Map(_, kind), Slot::Map { first, len }) => {
                let entries = self.tree.entries.get(*first..*first + *len);
                (kind, entries.unwrap_or_default())
            }
            _ => (self.kind, [].as_slice()),
        };
        entries
            .iter()
            .map(move |entry| (&*entry.key, self.tree.value(kind, entry.at)))
    }

    /// The alternative a union holds, counted in the order Go tries
    /// them, and the value. Nothing when the union is nil.
    #[must_use]
    pub fn choice(self) -> Option<(usize, Self)> {
        let (Shape::Union(places), Slot::Choice { alt, at }) = (self.kind.shape(), self.slot)
        else {
            return None;
        };
        let kind = kinds(places).nth(*alt)?;
        Some((*alt, self.tree.value(kind, *at)))
    }
}
