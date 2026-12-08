//! The values a note is made of.

use goregexp::Regex;

/// One argument of a note.
#[derive(Clone, Debug)]
pub enum Arg {
    /// `nil`.
    Nil,
    /// `true` or `false`.
    Bool(bool),
    /// An integer literal, in any base Go writes one in.
    Int(i64),
    /// A floating-point literal.
    Float(f64),
    /// A string literal, quoted or raw, with its escapes decoded.
    Str(String),
    /// A bare name, Go's `expect.Identifier`.
    Ident(String),
    /// `re"..."`: a compiled regular expression.
    Regex(Box<Regex>),
}

/// A `name=value` argument of a note.
#[derive(Clone, Debug)]
pub struct Named {
    /// The name before the `=`.
    pub name: String,
    /// The value after it.
    pub value: Arg,
}

/// One note of a comment: a name and its arguments.
#[derive(Clone, Debug)]
pub struct Note {
    /// A byte offset in the file, as Go gives it: the note's place in its
    /// comment counted from the comment's `@`, so one byte before the name
    /// for a note that follows the `@` directly.
    pub pos: usize,
    /// The name.
    pub name: String,
    /// The positional arguments. `None` is a note written with no
    /// parentheses, which Go tells apart from an empty list.
    pub args: Option<Vec<Arg>>,
    /// The named arguments, in the order written. No name repeats.
    pub named: Vec<Named>,
}

impl Note {
    /// The value of the named argument `name`.
    #[must_use]
    pub fn named_arg(&self, name: &str) -> Option<&Arg> {
        self.named
            .iter()
            .find(|named| named.name == name)
            .map(|named| &named.value)
    }
}
