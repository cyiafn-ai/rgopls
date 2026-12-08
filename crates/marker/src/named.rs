//! The named arguments of a marker, as what the marker takes them as:
//! upstream's `namedArg` and `namedArgFunc`. An argument that is not what
//! the marker takes is reported, and the marker goes on without it.

use expect::Arg;
use goregexp::Regex;
use gosyntax::literal::quote;
use protocol::Location;

use crate::args::{self, Matcher};
use crate::locate;
use crate::outcome::Halt;
use crate::run::{Bound, Mark, Run};

/// Reports that the named argument `name` is not of the Go type `wanted`.
/// Upstream reports what is left of the value after it failed to convert
/// it, which is nothing.
fn refuse(run: &mut Run<'_>, mark: &Mark<'_>, name: &str, wanted: &str) {
    let name = quote(name);
    run.error(
        mark,
        &format!("invalid value for {name}: could not convert <nil> (<nil>) to {wanted}"),
    );
}

/// Reports each named argument of `mark` that its marker does not take.
/// The marker runs all the same.
pub fn unexpected(run: &mut Run<'_>, mark: &Mark<'_>, allowed: &[&str]) {
    let named = mark.note.named.iter();
    for arg in named.filter(|arg| !allowed.contains(&&*arg.name)) {
        let name = quote(&arg.name);
        run.error(mark, &format!("unexpected named argument {name}"));
    }
}

/// The named argument `name` as a switch, which is off without one.
pub fn switch(run: &mut Run<'_>, mark: &Mark<'_>, name: &str) -> bool {
    match mark.note.named_arg(name) {
        None => false,
        Some(Arg::Bool(on)) => *on,
        Some(_) => {
            refuse(run, mark, name, "bool");
            false
        }
    }
}

/// The named argument `name` as a name, which is empty without one.
pub fn ident<'t>(run: &mut Run<'_>, mark: &Mark<'t>, name: &str) -> &'t str {
    match mark.note.named_arg(name) {
        None => "",
        Some(Arg::Ident(id)) => id,
        Some(_) => {
            refuse(run, mark, name, "expect.Identifier");
            ""
        }
    }
}

/// The named argument `name` as a regular expression.
pub fn regex<'t>(run: &mut Run<'_>, mark: &Mark<'t>, name: &str) -> Option<&'t Regex> {
    match mark.note.named_arg(name)? {
        Arg::Regex(regex) => Some(regex),
        Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Str(_) | Arg::Ident(_) => {
            refuse(run, mark, name, "*regexp.Regexp");
            None
        }
    }
}

/// The named argument `name` as what `convert` makes of it. A value it
/// cannot convert is reported with the reason.
fn converted<'t, T, F>(run: &mut Run<'t>, mark: &Mark<'t>, name: &str, convert: F) -> Option<T>
where
    F: FnOnce(&mut Run<'t>, &'t Arg) -> Result<T, Halt>,
{
    let arg = mark.note.named_arg(name)?;
    match convert(run, arg) {
        Ok(value) => Some(value),
        Err(Halt::Error(error) | Halt::Fatal(error)) => {
            let (name, value) = (quote(name), args::go_value(arg));
            run.error(mark, &format!("invalid value for {name}: {value}: {error}"));
            None
        }
    }
}

/// The place that the named argument `name` gives, when it gives one.
/// What is no place is reported as [`switch`] reports what is no switch.
pub fn place(run: &mut Run<'_>, mark: &Mark<'_>, name: &str) -> Option<Location> {
    let found = args::location(run, mark, mark.note.named_arg(name)?);
    if found.is_err() {
        // Upstream's report shows the place it falls back to, which is
        // none, as it shows any place: as text, and with a complaint.
        locate::show(run, &Location::default());
        refuse(run, mark, name, "string");
    }
    found.ok().filter(|place| *place != Location::default())
}

/// The matcher that the named argument `name` gives, which is empty
/// without one.
pub fn matcher<'t>(run: &mut Run<'t>, mark: &Mark<'t>, name: &str) -> Matcher<'t> {
    converted(run, mark, name, args::matcher).unwrap_or(Matcher::Text(""))
}

/// The place that the named argument `name` gives: upstream's
/// `convertNamedArgLocation`, which has words of its own for a name that
/// is bound to something else.
pub fn location<'t>(run: &mut Run<'t>, mark: &Mark<'t>, name: &str) -> Option<Location> {
    converted(run, mark, name, |run, arg| {
        if let Arg::Ident(id) = arg
            && let Some(other) = run.value(id)
            && !matches!(other, Bound::Location(_))
        {
            let other = other.go_value();
            return Err(Halt::Error(format!("invalid location value {other}")));
        }
        args::location(run, mark, arg)
    })
}
