//! What the types are made of: the table in `table/`, read by place.

use crate::table::{FIELDS, FIELDS_PER_PART, ROOTS, TYPES, TYPES_PER_PART};

/// A type of the table, named by its place there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeId(u16);

/// One Go type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Type {
    /// What Go's `reflect.Type.String` calls it, which errors show.
    pub name: &'static str,
    /// How JSON is read into it.
    pub shape: Shape,
}

/// How JSON is read into a type. A list of fields or of alternatives
/// holds places in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A `bool`.
    Bool,
    /// A string.
    Text,
    /// An `int32`.
    Int32,
    /// A `uint32`.
    Uint32,
    /// A `float64`.
    Float64,
    /// An `any`, which takes every value.
    Any,
    /// A `json.RawMessage`, which keeps the text of every value.
    Raw,
    /// A `protocol.DocumentURI`, which reads a string as a file URI.
    Uri,
    /// A `time.Time`, which reads a string as a time of RFC 3339.
    Time,
    /// A pointer to a type.
    Pointer(TypeId),
    /// A slice of a type.
    Slice(TypeId),
    /// A map from a key type, a string or a URI, to a value type.
    Map(TypeId, TypeId),
    /// A struct with these fields.
    Struct(&'static [u16]),
    /// `protocol.DocumentChange`: a struct of four pointers, of which
    /// the JSON object sets one, chosen by its members.
    Change(&'static [u16]),
    /// `protocol.InsertReplaceEdit`: a struct that refuses an object
    /// with neither range.
    Replace(&'static [u16]),
    /// A union: the first of these types that takes the value.
    Union(&'static [u16]),
}

/// One member that Go reads into a struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The name of the member.
    pub name: &'static str,
    /// The type of the field.
    pub kind: TypeId,
}

impl Shape {
    /// The places in the table of the fields of a struct, and nothing
    /// for another type.
    pub(crate) const fn fields(self) -> &'static [u16] {
        match self {
            Self::Struct(places) | Self::Change(places) | Self::Replace(places) => places,
            Self::Bool
            | Self::Text
            | Self::Int32
            | Self::Uint32
            | Self::Float64
            | Self::Any
            | Self::Raw
            | Self::Uri
            | Self::Time
            | Self::Pointer(_)
            | Self::Slice(_)
            | Self::Map(..)
            | Self::Union(_) => &[],
        }
    }
}

impl Field {
    /// The field called `name` of the type at `kind`.
    pub(crate) const fn new(name: &'static str, kind: u16) -> Self {
        let kind = TypeId(kind);
        Self { name, kind }
    }
}

impl Type {
    /// What stands for a place that is not in the table. No [`TypeId`]
    /// names such a place.
    const NOTHING: Self = Self::new("", Shape::Any);

    /// The type Go calls `name`, read as `shape`.
    pub(crate) const fn new(name: &'static str, shape: Shape) -> Self {
        Self { name, shape }
    }

    /// The pointer type `name` to the type at `to`.
    pub(crate) const fn pointer(name: &'static str, to: u16) -> Self {
        Self::new(name, Shape::Pointer(TypeId(to)))
    }

    /// The slice type `name` of the type at `of`.
    pub(crate) const fn slice(name: &'static str, of: u16) -> Self {
        Self::new(name, Shape::Slice(TypeId(of)))
    }

    /// The map type `name` from the type at `key` to the type at
    /// `value`.
    pub(crate) const fn map(name: &'static str, key: u16, value: u16) -> Self {
        Self::new(name, Shape::Map(TypeId(key), TypeId(value)))
    }

    /// What Go's `reflect.Type.Name` calls the type: its name without
    /// the package, and nothing for a type that has no name of its own,
    /// such as a slice.
    #[must_use]
    pub fn short(&self) -> &'static str {
        if self.name.contains(['[', ']', '*', '{', ' ']) {
            return "";
        }
        self.name.rsplit('.').next().unwrap_or_default()
    }
}

impl TypeId {
    /// The type that the parameters of a request decode into, by the
    /// name Go gives it, such as `ParamInitialize`, or the type that
    /// the editor's answer to a call decodes into, by the method of
    /// gopls's `protocol.Client` that makes the call, such as
    /// `Client.Configuration`, or `Go.Env`, the map that gopls decodes
    /// the output of `go env -json` into.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let at = ROOTS.binary_search_by(|(root, _)| (*root).cmp(name)).ok()?;
        ROOTS.get(at).map(|&(_, place)| Self(place))
    }

    /// The type.
    #[must_use]
    pub fn get(self) -> &'static Type {
        let place = usize::from(self.0);
        TYPES
            .get(place / TYPES_PER_PART)
            .and_then(|part| part.get(place % TYPES_PER_PART))
            .unwrap_or(&Type::NOTHING)
    }

    /// How JSON is read into the type.
    #[must_use]
    pub fn shape(self) -> Shape {
        self.get().shape
    }
}

/// The types at the places `places`: the alternatives of a union.
pub fn kinds(places: &'static [u16]) -> impl ExactSizeIterator<Item = TypeId> {
    places.iter().map(|&place| TypeId(place))
}

/// The fields at the places `places`: the fields of a struct.
pub fn fields(places: &'static [u16]) -> impl ExactSizeIterator<Item = &'static Field> {
    const NOTHING: Field = Field::new("", 0);
    places.iter().map(|&place| {
        let place = usize::from(place);
        FIELDS
            .get(place / FIELDS_PER_PART)
            .and_then(|part| part.get(place % FIELDS_PER_PART))
            .unwrap_or(&NOTHING)
    })
}

/// Every root with its name, for tests that walk the table.
#[cfg(test)]
pub fn roots() -> impl Iterator<Item = (&'static str, TypeId)> {
    ROOTS.iter().map(|&(name, place)| (name, TypeId(place)))
}
