//! The arguments of a marker, as the types a marker takes them as:
//! upstream's `convertArgs` and `convert`.

use expect::{Arg, Note};
use goregexp::Regex;
use gosyntax::literal::quote;
use protocol::Location;

use crate::golden;
use crate::locate::{self, Pattern};
use crate::outcome::Halt;
use crate::run::{Bound, Mark, Run};

/// What a marker wants some text of the server to be.
#[derive(Clone, Copy, Debug)]
pub enum Matcher<'t> {
    /// The expected output with this id.
    Golden(&'t str),
    /// Text the expression matches.
    Pattern(&'t Regex),
    /// Text that holds this text. The empty text is what a marker gets
    /// when it is given none.
    Text(&'t str),
}

impl Matcher<'_> {
    /// Whether the marker was given nothing to match.
    pub const fn is_empty(self) -> bool {
        matches!(self, Self::Text(text) if text.is_empty())
    }

    /// What the matcher wants, for a report.
    fn describe(self) -> String {
        match self {
            Self::Golden(id) => format!("content from @{id} entry"),
            Self::Pattern(regex) => format!("content matching {}", raw_quote(regex.as_str())),
            Self::Text(text) => format!("content with substring {}", quote(text)),
        }
    }
}

/// Checks `got` against `matcher` and reports a difference at `mark`.
pub fn check(run: &mut Run<'_>, mark: &Mark<'_>, matcher: Matcher<'_>, got: &str) {
    match matcher {
        Matcher::Golden(id) => golden::compare(run, mark, id, "", got.as_bytes()),
        Matcher::Pattern(regex) if regex.is_match(got.as_bytes()) => {}
        Matcher::Pattern(regex) => {
            let (got, pattern) = (quote(got), raw_quote(regex.as_str()));
            run.error(
                mark,
                &format!("got {got}, does not match pattern {pattern}"),
            );
        }
        Matcher::Text(text) if got.contains(text) => {}
        Matcher::Text(text) => {
            let (got, text) = (quote(got), quote(text));
            run.error(mark, &format!("got {got}, want substring {text}"));
        }
    }
}

/// Checks that the server answered with an error that `matcher` matches.
pub fn check_error<T>(
    run: &mut Run<'_>,
    mark: &Mark<'_>,
    matcher: Matcher<'_>,
    answer: Result<T, String>,
) {
    match answer {
        Ok(_) => {
            let name = &mark.note.name;
            let wanted = matcher.describe();
            run.error(
                mark,
                &format!("@{name} succeeded unexpectedly, want {wanted}"),
            );
        }
        Err(message) => check(run, mark, matcher, &message),
    }
}

/// `text` between backquotes when Go can write it so, and as a quoted
/// string when not: what Go's `%#q` writes.
fn raw_quote(text: &str) -> String {
    let plain = |ch: char| ch == '\t' || !(ch < ' ' || matches!(ch, '`' | '\u{7f}' | '\u{feff}'));
    if text.chars().all(plain) {
        format!("`{text}`")
    } else {
        quote(text)
    }
}

/// The Go type that upstream's parser gives an argument, as `%T` names
/// it.
const fn go_type(arg: &Arg) -> &'static str {
    match arg {
        Arg::Nil => "<nil>",
        Arg::Bool(_) => "bool",
        Arg::Int(_) => "int64",
        Arg::Float(_) => "float64",
        Arg::Str(_) => "string",
        Arg::Ident(_) => "expect.Identifier",
        Arg::Regex(_) => "*regexp.Regexp",
    }
}

/// An argument as Go's `%v` writes it.
fn go_value(arg: &Arg) -> String {
    match arg {
        Arg::Nil => "<nil>".to_owned(),
        Arg::Bool(value) => value.to_string(),
        Arg::Int(value) => value.to_string(),
        Arg::Float(value) => value.to_string(),
        Arg::Str(text) | Arg::Ident(text) => text.clone(),
        Arg::Regex(regex) => regex.as_str().to_owned(),
    }
}

/// The place an argument names.
pub fn location(run: &Run<'_>, mark: &Mark<'_>, arg: &Arg) -> Result<Location, Halt> {
    let bound = match arg {
        Arg::Ident(id) => run.value(id),
        Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Str(_) | Arg::Regex(_) => None,
    };
    let found = match (bound, arg) {
        (Some(Bound::Location(location)), _) => Ok(location.clone()),
        (None, Arg::Str(text)) => locate::find_on_line(run, mark, Pattern::Text(text)),
        (None, Arg::Regex(regex)) => locate::find_on_line(run, mark, Pattern::Regex(regex)),
        (None, Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Ident(_)) => {
            Err(format!(
                "cannot convert argument type {} to location (must be a string or regexp to match the preceding line)",
                go_type(arg)
            ))
        }
    };
    found.map_err(Halt::Error)
}

/// The named argument `name` of a marker as a switch, which is off
/// without one.
pub fn switch(run: &mut Run<'_>, mark: &Mark<'_>, name: &str) -> bool {
    match mark.note.named_arg(name) {
        None => false,
        Some(Arg::Bool(on)) => *on,
        Some(_) => {
            let name = quote(name);
            // Upstream reports what is left of the value after it failed
            // to convert it, which is nothing.
            run.error(
                mark,
                &format!("invalid value for {name}: could not convert <nil> (<nil>) to bool"),
            );
            false
        }
    }
}

/// The matcher that the named argument `name` of a marker gives, which
/// is empty without one.
pub fn named_matcher<'t>(run: &mut Run<'t>, mark: &Mark<'t>, name: &str) -> Matcher<'t> {
    let Some(arg) = mark.note.named_arg(name) else {
        return Matcher::Text("");
    };
    match matcher(run, arg) {
        Ok(matcher) => matcher,
        Err(Halt::Error(error) | Halt::Fatal(error)) => {
            let (name, value) = (quote(name), go_value(arg));
            run.error(mark, &format!("invalid value for {name}: {value}: {error}"));
            Matcher::Text("")
        }
    }
}

/// What a matcher argument is: text, an expression, or the id of expected
/// output.
pub fn matcher<'t>(run: &mut Run<'t>, arg: &'t Arg) -> Result<Matcher<'t>, Halt> {
    match arg {
        Arg::Str(text) => Ok(Matcher::Text(text)),
        Arg::Regex(regex) => Ok(Matcher::Pattern(regex)),
        Arg::Ident(id) => {
            run.goldens.name(id);
            Ok(Matcher::Golden(id))
        }
        Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) => Err(Halt::Error(format!(
            "cannot convert {} to wantError (want: string, regexp, or identifier)",
            go_type(arg)
        ))),
    }
}

/// The positional arguments of a note, taken one by one.
#[derive(Clone, Debug)]
pub struct Args<'t> {
    name: &'t str,
    rest: &'t [Arg],
}

/// Whether an argument is `_`, which stands for the zero value.
fn is_blank(arg: &Arg) -> bool {
    matches!(arg, Arg::Ident(id) if id == "_")
}

impl<'t> Args<'t> {
    /// The arguments of `note` from the one at `skip` on.
    pub fn new(note: &'t Note, skip: usize) -> Self {
        let all = note.args.as_deref().unwrap_or_default();
        Self {
            name: &note.name,
            rest: all.get(skip..).unwrap_or_default(),
        }
    }

    /// The next argument.
    fn next(&mut self) -> Result<&'t Arg, Halt> {
        let Some((first, rest)) = self.rest.split_first() else {
            return Err(Halt::Error(format!(
                "not enough arguments to {}",
                self.name
            )));
        };
        self.rest = rest;
        Ok(first)
    }

    /// Checks that the marker has taken every argument.
    pub fn end(&self) -> Result<(), Halt> {
        if self.rest.is_empty() {
            return Ok(());
        }
        Err(Halt::Error(format!("too many arguments to {}", self.name)))
    }

    /// The next argument as a place.
    pub fn location(&mut self, run: &Run<'_>, mark: &Mark<'_>) -> Result<Location, Halt> {
        let arg = self.next()?;
        if is_blank(arg) {
            return Ok(Location::default());
        }
        location(run, mark, arg)
    }

    /// Every argument that is left, as places.
    pub fn locations(&mut self, run: &Run<'_>, mark: &Mark<'_>) -> Result<Vec<Location>, Halt> {
        let mut locations = Vec::with_capacity(self.rest.len());
        while !self.rest.is_empty() {
            locations.push(self.location(run, mark)?);
        }
        Ok(locations)
    }

    /// The next argument as a matcher.
    pub fn matcher(&mut self, run: &mut Run<'t>) -> Result<Matcher<'t>, Halt> {
        let arg = self.next()?;
        if is_blank(arg) {
            return Ok(Matcher::Text(""));
        }
        matcher(run, arg)
    }

    /// The next argument as a regular expression.
    pub fn regex(&mut self, run: &Run<'_>) -> Result<&'t Regex, Halt> {
        let arg = self.next()?;
        let (value, kind) = match arg {
            Arg::Regex(regex) => return Ok(regex),
            Arg::Ident(id) => match run.value(id) {
                Some(Bound::Location(location)) => {
                    (locate::go_value(location), "protocol.Location")
                }
                None => (go_value(arg), go_type(arg)),
            },
            Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Str(_) => {
                (go_value(arg), go_type(arg))
            }
        };
        Err(Halt::Error(format!(
            "cannot convert {value} ({kind}) to *regexp.Regexp"
        )))
    }

    /// The first argument as a name to bind.
    pub fn ident(&mut self) -> Result<&'t str, Halt> {
        if let Some((Arg::Ident(id), rest)) = self.rest.split_first() {
            self.rest = rest;
            return Ok(id);
        }
        Err(Halt::Error(
            "first argument to a value marker function must be an identifier".to_owned(),
        ))
    }
}
