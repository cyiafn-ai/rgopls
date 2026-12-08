//! The JSON value tree.

use std::borrow::Cow;

/// A JSON value. Strings borrow from the parsed input when they can.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value<'a> {
    /// `null`.
    #[default]
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(Number),
    /// A string.
    String(Cow<'a, str>),
    /// An array.
    Array(Vec<Self>),
    /// An object.
    Object(Object<'a>),
}

/// A JSON number. A literal with no fraction or exponent that fits `i64` is
/// an `Int`; everything else is a `Float`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// An integer.
    Int(i64),
    /// Any other number.
    Float(f64),
}

/// The largest magnitude below which every integer is exact in an `f64`.
const EXACT_INTEGER_LIMIT: f64 = 9_007_199_254_740_992.0;
/// 2^32 as a float.
const TWO_POW_32: f64 = 4_294_967_296.0;

impl Number {
    /// The value as an integer, if it is one exactly.
    #[must_use]
    pub fn as_i64(self) -> Option<i64> {
        match self {
            Self::Int(int) => Some(int),
            Self::Float(float) => {
                let exact = float.fract() == 0.0 && float.abs() < EXACT_INTEGER_LIMIT;
                // Formatting and parsing is the lossless float-to-integer
                // conversion that needs no cast.
                exact.then(|| format!("{float:.0}").parse().ok()).flatten()
            }
        }
    }

    /// The value as a float. Integers beyond 2^53 round to the nearest
    /// float, as in Go.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Int(int) => {
                // Both halves convert exactly, and the sum rounds once.
                let high = i32::try_from(int >> 32).unwrap_or_default();
                let low = u32::try_from(int & 0xffff_ffff).unwrap_or_default();
                f64::from(high).mul_add(TWO_POW_32, f64::from(low))
            }
            Self::Float(float) => float,
        }
    }
}

/// One `"key": value` pair of an [`Object`].
#[derive(Clone, Debug, PartialEq)]
struct Member<'a> {
    key: Cow<'a, str>,
    value: Value<'a>,
}

/// A JSON object. Members keep the order they were written or inserted in,
/// and lookups scan: LSP objects are small, and a scan over a dozen members
/// beats hashing them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Object<'a> {
    members: Vec<Member<'a>>,
}

impl<'a> Object<'a> {
    /// An empty object.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            members: Vec::new(),
        }
    }

    /// The number of members.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether there are no members.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// The value of `key`. When parsed input repeated a key, the last one
    /// wins, as it does when Go decodes into a map.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value<'a>> {
        let member = self.members.iter().rfind(|member| member.key == key)?;
        Some(&member.value)
    }

    /// The value of `key`, for changing in place.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value<'a>> {
        let member = self.members.iter_mut().rfind(|member| member.key == key)?;
        Some(&mut member.value)
    }

    /// Sets `key` to `value`, in place if the key exists, else at the end.
    pub fn insert<K: Into<Cow<'a, str>>>(&mut self, key: K, value: Value<'a>) {
        let key = key.into();
        match self.get_mut(&key) {
            Some(existing) => *existing = value,
            None => self.push(key, value),
        }
    }

    /// Appends a member without looking for an existing key.
    pub(crate) fn push(&mut self, key: Cow<'a, str>, value: Value<'a>) {
        self.members.push(Member { key, value });
    }

    /// Removes `key` and returns its value.
    pub fn remove(&mut self, key: &str) -> Option<Value<'a>> {
        let index = self.members.iter().rposition(|member| member.key == key)?;
        Some(self.members.remove(index).value)
    }

    /// The members in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &Value<'a>)> {
        self.members
            .iter()
            .map(|member| (member.key.as_ref(), &member.value))
    }

    /// Orders the members by key bytes, the order Go writes a map in.
    pub fn sort_keys(&mut self) {
        self.members
            .sort_by(|left, right| left.key.as_bytes().cmp(right.key.as_bytes()));
    }

    /// A copy that borrows nothing.
    fn into_owned(self) -> Object<'static> {
        let own = |member: Member<'a>| Member {
            key: Cow::Owned(member.key.into_owned()),
            value: member.value.into_owned(),
        };
        Object {
            members: self.members.into_iter().map(own).collect(),
        }
    }
}

impl<'a> Value<'a> {
    /// Whether this is `null`.
    #[must_use]
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// The boolean, if this is one.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        if let Self::Bool(value) = self {
            Some(*value)
        } else {
            None
        }
    }

    /// The number, if this is one.
    #[must_use]
    pub const fn as_number(&self) -> Option<Number> {
        if let Self::Number(number) = self {
            Some(*number)
        } else {
            None
        }
    }

    /// The integer, if this is a number with an exact integer value.
    #[must_use]
    pub fn as_i64(&self) -> Option<i64> {
        self.as_number()?.as_i64()
    }

    /// The number as a float, if this is a number.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        Some(self.as_number()?.as_f64())
    }

    /// The string, if this is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        if let Self::String(text) = self {
            Some(text)
        } else {
            None
        }
    }

    /// The elements, if this is an array.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Self]> {
        if let Self::Array(elements) = self {
            Some(elements)
        } else {
            None
        }
    }

    /// The object, if this is one.
    #[must_use]
    pub const fn as_object(&self) -> Option<&Object<'a>> {
        if let Self::Object(object) = self {
            Some(object)
        } else {
            None
        }
    }

    /// The object, for changing in place, if this is one.
    pub const fn as_object_mut(&mut self) -> Option<&mut Object<'a>> {
        if let Self::Object(object) = self {
            Some(object)
        } else {
            None
        }
    }

    /// The member `key`, if this is an object that has it.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Self> {
        self.as_object()?.get(key)
    }

    /// The element at `index`, if this is an array that long.
    #[must_use]
    pub fn at(&self, index: usize) -> Option<&Self> {
        self.as_array()?.get(index)
    }

    /// Orders the members of every object in the value by key bytes, as
    /// Go writes a map, so that two values that hold the same are written
    /// the same.
    pub fn sort_keys(&mut self) {
        match self {
            Self::Array(items) => items.iter_mut().for_each(Self::sort_keys),
            Self::Object(object) => {
                object.sort_keys();
                let members = object.members.iter_mut();
                members.for_each(|member| member.value.sort_keys());
            }
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) => {}
        }
    }

    /// A copy that borrows nothing. It recurses once per nesting level, which
    /// [`crate::MAX_DEPTH`] bounds for parsed values.
    #[must_use]
    pub fn into_owned(self) -> Value<'static> {
        match self {
            Self::Null => Value::Null,
            Self::Bool(value) => Value::Bool(value),
            Self::Number(number) => Value::Number(number),
            Self::String(text) => Value::String(Cow::Owned(text.into_owned())),
            Self::Array(elements) => {
                Value::Array(elements.into_iter().map(Self::into_owned).collect())
            }
            Self::Object(object) => Value::Object(object.into_owned()),
        }
    }
}

impl From<bool> for Value<'_> {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i32> for Value<'_> {
    fn from(value: i32) -> Self {
        Self::Number(Number::Int(i64::from(value)))
    }
}

impl From<i64> for Value<'_> {
    fn from(value: i64) -> Self {
        Self::Number(Number::Int(value))
    }
}

impl From<u32> for Value<'_> {
    fn from(value: u32) -> Self {
        Self::Number(Number::Int(i64::from(value)))
    }
}

impl From<f64> for Value<'_> {
    fn from(value: f64) -> Self {
        Self::Number(Number::Float(value))
    }
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(value: &'a str) -> Self {
        Self::String(Cow::Borrowed(value))
    }
}

impl From<String> for Value<'_> {
    fn from(value: String) -> Self {
        Self::String(Cow::Owned(value))
    }
}

impl From<Vec<Self>> for Value<'_> {
    fn from(value: Vec<Self>) -> Self {
        Self::Array(value)
    }
}

impl<'a, const N: usize> From<[(&'a str, Self); N]> for Value<'a> {
    /// An object with the members `members`, in that order.
    fn from(members: [(&'a str, Self); N]) -> Self {
        let mut object = Object::new();
        for (key, value) in members {
            object.insert(key, value);
        }
        Self::Object(object)
    }
}

impl<'a> From<Object<'a>> for Value<'a> {
    fn from(value: Object<'a>) -> Self {
        Self::Object(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{Number, Object, Value};

    #[test]
    fn insert_replaces_in_place_and_appends_new_keys() {
        let mut object = Object::new();
        object.insert("b", Value::from(1));
        object.insert("a", Value::from(2));
        object.insert("b", Value::from(3));
        let members: Vec<_> = object.iter().collect();
        assert_eq!(
            members,
            [("b", &Value::from(3)), ("a", &Value::from(2))],
            "order"
        );
        assert_eq!(object.remove("b"), Some(Value::from(3)), "remove");
        assert_eq!(object.len(), 1, "length after remove");
        assert_eq!(object.get("b"), None, "removed key");
    }

    #[test]
    fn sort_keys_orders_by_bytes() {
        let mut object = Object::new();
        for key in ["b", "B", "a", "é"] {
            object.insert(key, Value::Null);
        }
        object.sort_keys();
        let keys: Vec<_> = object.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, ["B", "a", "b", "é"], "sorted keys");
    }

    #[test]
    fn sort_keys_of_a_value_orders_every_object_in_it() {
        let mut value = crate::parse(br#"{"b":[{"d":1,"c":{"f":2,"e":3}}],"a":null}"#).unwrap();
        value.sort_keys();
        let sorted = r#"{"a":null,"b":[{"c":{"e":3,"f":2},"d":1}]}"#;
        assert_eq!(crate::to_string(&value), sorted, "sorted at every depth");
    }

    #[test]
    fn numbers_convert_only_when_exact() {
        assert_eq!(Number::Float(3.0).as_i64(), Some(3), "integral float");
        assert_eq!(Number::Float(-0.0).as_i64(), Some(0), "negative zero");
        assert_eq!(Number::Float(3.5).as_i64(), None, "fraction");
        assert_eq!(Number::Float(1e300).as_i64(), None, "too large");
        assert_eq!(Number::Float(f64::NAN).as_i64(), None, "not a number");
        assert_eq!(Number::Int(i64::MAX).as_i64(), Some(i64::MAX), "integer");
        assert!(
            (Number::Int(7).as_f64() - 7.0).abs() < f64::EPSILON,
            "small integer"
        );
        let large = Number::Int(1 << 40).as_f64();
        assert!(
            (large - 1_099_511_627_776.0).abs() < f64::EPSILON,
            "large integer"
        );
    }

    #[test]
    fn accessors_return_none_for_other_kinds() {
        let text = Value::from("x");
        assert_eq!(text.as_str(), Some("x"), "string");
        assert_eq!(text.as_bool(), None, "not a bool");
        assert_eq!(text.as_i64(), None, "not a number");
        assert!(
            text.as_array().is_none() && text.as_object().is_none(),
            "not a container"
        );
        let array = Value::from(vec![Value::from(true), Value::Null]);
        assert_eq!(
            array.at(0).and_then(Value::as_bool),
            Some(true),
            "first element"
        );
        assert!(array.at(1).is_some_and(Value::is_null), "second element");
        assert!(array.at(2).is_none() && array.get("k").is_none(), "missing");
    }
}
