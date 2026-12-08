//! The arguments of a marker, as the types a marker takes them as:
//! upstream's `convertArgs` and `convert`.

use expect::{Arg, Note};
use goregexp::Regex;
use gosyntax::literal::quote;
use protocol::Location;

use crate::golden;
use crate::locate::{self, Pattern};
use crate::outcome::Halt;
use crate::run::{Bound, Highlight, Item, Mark, Run, Target};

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
pub fn go_value(arg: &Arg) -> String {
    match arg {
        Arg::Nil => "<nil>".to_owned(),
        Arg::Bool(value) => value.to_string(),
        Arg::Int(value) => value.to_string(),
        Arg::Float(value) => value.to_string(),
        Arg::Str(text) | Arg::Ident(text) => text.clone(),
        Arg::Regex(regex) => regex.as_str().to_owned(),
    }
}

/// What an argument is bound to, when it is a name that a value marker
/// has bound.
fn bound<'r>(run: &'r Run<'_>, arg: &Arg) -> Option<&'r Bound> {
    match arg {
        Arg::Ident(id) => run.value(id),
        Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Str(_) | Arg::Regex(_) => None,
    }
}

/// The place an argument names.
pub fn location(run: &Run<'_>, mark: &Mark<'_>, arg: &Arg) -> Result<Location, Halt> {
    let bound = bound(run, arg);
    let found = match (bound, arg) {
        (Some(Bound::Location(location)), _) => Ok(location.clone()),
        (None, Arg::Str(text)) => locate::find_on_line(run, mark, Pattern::Text(text)),
        (None, Arg::Regex(regex)) => locate::find_on_line(run, mark, Pattern::Regex(regex)),
        (Some(Bound::Item(_) | Bound::Highlight(_) | Bound::Target(_)), _)
        | (None, Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Ident(_)) => {
            Err(format!(
                "cannot convert argument type {} to location (must be a string or regexp to match the preceding line)",
                bound.map_or_else(|| go_type(arg), Bound::go_type)
            ))
        }
    };
    found.map_err(Halt::Error)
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

/// The report that a marker takes something else than `arg` where it is.
/// A name that is bound is reported as what it is bound to.
fn mismatch(run: &Run<'_>, arg: &Arg, wanted: &str) -> Halt {
    let (value, kind) = bound(run, arg).map_or_else(
        || (go_value(arg), go_type(arg)),
        |bound| (bound.go_value(), bound.go_type()),
    );
    Halt::Error(format!("cannot convert {value} ({kind}) to {wanted}"))
}

/// Takes from what a name is bound to the value of one kind.
type Pick<T> = fn(&Bound) -> Option<&T>;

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
        if let Arg::Regex(regex) = arg {
            return Ok(regex);
        }
        Err(mismatch(run, arg, "*regexp.Regexp"))
    }

    /// The next argument as text.
    pub fn text(&mut self, run: &Run<'_>) -> Result<&'t str, Halt> {
        let arg = self.next()?;
        if let Arg::Str(text) = arg {
            return Ok(text);
        }
        if is_blank(arg) {
            return Ok("");
        }
        Err(mismatch(run, arg, "string"))
    }

    /// Every argument that is left, as text.
    pub fn texts(&mut self, run: &Run<'_>) -> Result<Vec<&'t str>, Halt> {
        let mut texts = Vec::with_capacity(self.rest.len());
        while !self.rest.is_empty() {
            texts.push(self.text(run)?);
        }
        Ok(texts)
    }

    /// The next argument as the label of a completion item: text, or a
    /// name that `@item` bound. Upstream's `convertCompletionLabel`.
    pub fn label(&mut self, run: &Run<'_>) -> Result<String, Halt> {
        let arg = self.next()?;
        match (bound(run, arg), arg) {
            (Some(Bound::Item(item)), _) => Ok(item.label.clone()),
            (None, Arg::Str(text)) => Ok(text.clone()),
            (None, _) if is_blank(arg) => Ok(String::new()),
            (bound, _) => Err(Halt::Error(format!(
                "cannot convert argument type {} to completion label (must be a string or completion item)",
                bound.map_or_else(|| go_type(arg), Bound::go_type)
            ))),
        }
    }

    /// Every argument that is left, as labels of completion items.
    pub fn labels(&mut self, run: &Run<'_>) -> Result<Vec<String>, Halt> {
        let mut labels = Vec::with_capacity(self.rest.len());
        while !self.rest.is_empty() {
            labels.push(self.label(run)?);
        }
        Ok(labels)
    }

    /// The next argument as what a value marker bound its name to, when
    /// `pick` takes that. `_` is the zero value. `wanted` is the Go type.
    fn value<T>(&mut self, run: &Run<'_>, wanted: &str, pick: Pick<T>) -> Result<T, Halt>
    where
        T: Clone + Default,
    {
        let arg = self.next()?;
        match bound(run, arg) {
            None if is_blank(arg) => Ok(T::default()),
            bound => bound
                .and_then(pick)
                .cloned()
                .ok_or_else(|| mismatch(run, arg, wanted)),
        }
    }

    /// Every argument that is left, as [`Args::value`] reads one.
    fn values<T>(&mut self, run: &Run<'_>, wanted: &str, pick: Pick<T>) -> Result<Vec<T>, Halt>
    where
        T: Clone + Default,
    {
        let mut values = Vec::with_capacity(self.rest.len());
        while !self.rest.is_empty() {
            values.push(self.value(run, wanted, pick)?);
        }
        Ok(values)
    }

    /// Every argument that is left, as what `@item` bound each name to.
    pub fn items(&mut self, run: &Run<'_>) -> Result<Vec<Item>, Halt> {
        self.values(run, "marker.completionItem", Bound::item)
    }

    /// The next argument as what `@hiloc` bound its name to.
    pub fn highlight(&mut self, run: &Run<'_>) -> Result<Highlight, Halt> {
        self.value(run, "protocol.DocumentHighlight", Bound::highlight)
    }

    /// Every argument that is left, as what `@hiloc` bound each name to.
    pub fn highlights(&mut self, run: &Run<'_>) -> Result<Vec<Highlight>, Halt> {
        self.values(run, "protocol.DocumentHighlight", Bound::highlight)
    }

    /// Every argument that is left, as what `@target` bound each name to.
    pub fn targets(&mut self, run: &Run<'_>) -> Result<Vec<Target>, Halt> {
        self.values(run, "command.TargetMatch", Bound::target)
    }

    /// The next argument as a whole number.
    pub fn int(&mut self, run: &Run<'_>) -> Result<i64, Halt> {
        let arg = self.next()?;
        if let Arg::Int(number) = arg {
            return Ok(*number);
        }
        Err(mismatch(run, arg, "int64"))
    }

    /// The next argument as a name that no value marker has bound, which
    /// is empty for `_`.
    pub fn name(&mut self, run: &Run<'_>) -> Result<&'t str, Halt> {
        let arg = self.next()?;
        match (bound(run, arg), arg) {
            (None, Arg::Ident(_)) if is_blank(arg) => Ok(""),
            (None, Arg::Ident(id)) => Ok(id),
            _ => Err(mismatch(run, arg, "expect.Identifier")),
        }
    }

    /// The next argument as the id of expected output. Upstream panics
    /// when a marker uses the expected output that `_` stands for. Here
    /// `_` is an id like any other, of output the archive cannot have.
    pub fn golden(&mut self, run: &mut Run<'t>) -> Result<&'t str, Halt> {
        let arg = self.next()?;
        if let Arg::Ident(id) = arg {
            run.goldens.name(id);
            return Ok(id);
        }
        Err(Halt::Error(format!(
            "invalid input type {}: golden key must be an identifier",
            go_type(arg)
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
