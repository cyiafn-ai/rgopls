//! Directive comments such as `//go:embed a b`: Go's `ast.ParseDirective`
//! and `Directive.ParseArgs`.

use std::borrow::Cow;

use gounicode::{decode_first, fields, is_space, trim_space, trim_space_start};

use super::comment::tool_len;
use crate::literal::{Prefix, unquote_prefix};

/// A comment of the form `//tool:name args`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Directive<'a> {
    /// What is before the colon, such as `go`.
    pub tool: &'a [u8],
    /// What is after the colon, up to the first white space.
    pub name: &'a [u8],
    /// The rest, without the white space around it.
    pub args: &'a [u8],
    /// Where `args` starts, counted in bytes from the first slash of the
    /// comment. Without arguments it is the length of the comment.
    pub args_offset: usize,
}

/// One argument of a directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectiveArg<'a> {
    /// The argument. One that was written as a string literal is the
    /// value of the literal.
    pub arg: Cow<'a, [u8]>,
    /// Where it starts, counted like [`Directive::args_offset`].
    pub offset: usize,
}

/// The text of a directive that is still to be read, and where it is.
struct Unread<'a> {
    rest: &'a [u8],
    offset: usize,
}

impl<'a> Unread<'a> {
    /// Takes the first `len` bytes.
    fn take(&mut self, len: usize) -> &'a [u8] {
        let (taken, rest) = self.rest.split_at_checked(len).unwrap_or((self.rest, b""));
        self.rest = rest;
        self.offset += taken.len();
        taken
    }

    /// Takes what is before the first white space. The text must not
    /// start with white space.
    fn take_non_space(&mut self) -> &'a [u8] {
        let word = fields(self.rest).next().unwrap_or_default();
        self.take(word.len())
    }

    /// Takes the string literal at the start, and answers its value.
    /// `None` means that there is none, or that something other than
    /// white space follows it.
    fn take_literal(&mut self) -> Option<Cow<'a, [u8]>> {
        let Prefix { value, len } = unquote_prefix(self.rest).ok()?;
        self.take(len);
        let after = decode_first(self.rest);
        after.is_none_or(|(ch, _)| is_space(ch)).then_some(value)
    }

    /// Passes over the white space at the start.
    fn skip_space(&mut self) {
        let spaces = self.rest.len() - trim_space_start(self.rest).len();
        self.take(spaces);
    }
}

impl<'a> Directive<'a> {
    /// Reads the comment `text`, which starts with its slashes, as a
    /// directive: Go's `ParseDirective`. `None` means that it is an
    /// ordinary comment.
    #[must_use]
    pub fn parse(text: &'a [u8]) -> Option<Self> {
        let mut unread = Unread {
            rest: text.strip_prefix(b"//")?,
            offset: 2,
        };
        let tool = unread.take(tool_len(unread.rest)?);
        unread.take(1);
        let name = unread.take_non_space();
        unread.skip_space();
        Some(Self {
            tool,
            name,
            args: trim_space(unread.rest),
            args_offset: unread.offset,
        })
    }

    /// Splits the arguments at white space: Go's `Directive.ParseArgs`.
    /// An argument that starts with `"` or a back quote is a string
    /// literal. `None` means that one of those is not a literal, or that
    /// something other than white space follows it.
    #[must_use]
    pub fn parse_args(&self) -> Option<Vec<DirectiveArg<'a>>> {
        let mut unread = Unread {
            rest: self.args,
            offset: self.args_offset,
        };
        let mut args = Vec::new();
        loop {
            unread.skip_space();
            let offset = unread.offset;
            let Some(&first) = unread.rest.first() else {
                return Some(args);
            };
            let arg = if matches!(first, b'`' | b'"') {
                unread.take_literal()?
            } else {
                Cow::Borrowed(unread.take_non_space())
            };
            args.push(DirectiveArg { arg, offset });
        }
    }
}
