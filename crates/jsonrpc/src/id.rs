//! The identifier that ties a response to its call.

use std::borrow::Cow;
use std::fmt;

use gosyntax::literal::quote;

/// The id of a call: a number or a name.
///
/// As in Go, the empty name is the number zero: `"id":""` reads as `0`, and
/// is answered with `"id":0`.
///
/// Ids have an order, numbers before names, so that they can be the keys
/// of a tree. The order means nothing else.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id<'a>(Kind<'a>);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind<'a> {
    Number(i64),
    Name(Cow<'a, str>),
}

impl<'a> Id<'a> {
    /// The id that is the number `number`.
    #[must_use]
    pub const fn number(number: i64) -> Self {
        Self(Kind::Number(number))
    }

    /// The id that is the string `name`.
    #[must_use]
    pub fn name<T: Into<Cow<'a, str>>>(name: T) -> Self {
        let name = name.into();
        if name.is_empty() {
            return Self::number(0);
        }
        Self(Kind::Name(name))
    }

    /// The number, if the id is one.
    #[must_use]
    pub const fn as_number(&self) -> Option<i64> {
        match self.0 {
            Kind::Number(number) => Some(number),
            Kind::Name(_) => None,
        }
    }

    /// The name, if the id is one.
    #[must_use]
    pub fn as_name(&self) -> Option<&str> {
        match &self.0 {
            Kind::Number(_) => None,
            Kind::Name(name) => Some(name),
        }
    }

    /// The same id, borrowing nothing.
    #[must_use]
    pub fn into_owned(self) -> Id<'static> {
        match self.0 {
            Kind::Number(number) => Id::number(number),
            Kind::Name(name) => Id(Kind::Name(Cow::Owned(name.into_owned()))),
        }
    }

    /// The id in the form that tells a number from a name, which is Go's
    /// `%q`: `#43` for a number and `"life"` for a name.
    #[must_use]
    pub const fn quoted(&self) -> Quoted<'_> {
        Quoted(self)
    }

    /// Appends the id as JSON.
    pub(crate) fn write(&self, out: &mut String) {
        match &self.0 {
            Kind::Number(number) => json::write_int(out, *number),
            Kind::Name(name) => json::write_str(out, name),
        }
    }
}

/// Writes the id as Go's `%v` does: the number, or the name as it is.
impl fmt::Display for Id<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Kind::Number(number) => number.fmt(f),
            Kind::Name(name) => f.write_str(name),
        }
    }
}

/// An [`Id`] that displays as [`Id::quoted`] describes.
#[derive(Clone, Copy, Debug)]
pub struct Quoted<'a>(&'a Id<'a>);

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0.0 {
            Kind::Number(number) => write!(f, "#{number}"),
            Kind::Name(name) => f.write_str(&quote(name)),
        }
    }
}
