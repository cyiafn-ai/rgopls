//! Go's `flag` package: how arguments are read as the flags of a command.

use std::fmt;

use gosyntax::literal::{parse_bool, quote};

use super::command::{Flag, Kind};
use crate::duration;

/// The value a flag was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'a> {
    /// The value of a [`Kind::Bool`] flag.
    Bool(bool),
    /// The value of a [`Kind::Text`] flag.
    Text(&'a str),
    /// The value of a [`Kind::Duration`] flag, in nanoseconds.
    Duration(i64),
}

/// Writes the value as Go's `flag.Value.String` does.
impl fmt::Display for Value<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Bool(value) => value.fmt(f),
            Self::Text(value) => f.write_str(value),
            Self::Duration(nanos) => f.write_str(&duration::format(nanos)),
        }
    }
}

/// A flag that was given, under the name it was given by.
#[derive(Debug)]
pub struct Assigned<'a> {
    /// The flag.
    pub flag: &'static Flag,
    /// The name used for it.
    pub name: &'a str,
    /// Its value.
    pub value: Value<'a>,
}

impl Assigned<'_> {
    /// Whether the flag was given another value than it has anyway.
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.value.to_string() != self.flag.default
    }
}

/// Why reading flags stopped before the arguments did.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// `-h` or `-help` was given, and the command has no flag of that
    /// name.
    Help,
    /// An argument is no flag of the command or has a value that does
    /// not fit. This holds the text of Go's error.
    Wrong(String),
}

/// What reading the flags at the start of some arguments gave.
#[derive(Debug)]
pub struct Parsed<'a> {
    /// The flags given, in the order given, up to a failure.
    pub set: Vec<Assigned<'a>>,
    /// The arguments after the flags.
    pub rest: Vec<&'a str>,
    /// Why reading stopped early, if it did.
    pub failure: Option<Failure>,
}

impl<'a> Parsed<'a> {
    /// The last value given to `flag`, under any of its names.
    pub fn last(&self, flag: &Flag) -> Option<Value<'a>> {
        let last = self
            .set
            .iter()
            .rev()
            .find(|given| given.flag.names == flag.names);
        last.map(|given| given.value)
    }

    /// Whether the flag was last set to true.
    pub fn is_on(&self, flag: &Flag) -> bool {
        self.last(flag) == Some(Value::Bool(true))
    }

    /// The flags as Go's `FlagSet.Visit` shows them: each name that was
    /// used, once, in the order of the names, with the last value of its
    /// flag. The names of one flag share a value.
    pub fn settled(&self) -> Vec<Assigned<'a>> {
        let mut settled: Vec<Assigned<'a>> = Vec::new();
        for given in &self.set {
            if settled.iter().any(|kept| kept.name == given.name) {
                continue;
            }
            let value = self.last(given.flag).unwrap_or(given.value);
            settled.push(Assigned {
                flag: given.flag,
                name: given.name,
                value,
            });
        }
        settled.sort_by_key(|given| given.name);
        settled
    }
}

/// One step of reading flags.
enum Step<'a> {
    /// A flag, and how many arguments it took.
    Flag(Assigned<'a>, usize),
    /// The flags are over, after this many more arguments.
    Over(usize),
    /// Reading failed.
    Failed(Failure),
}

/// Reads the flags among `flags` that `args` start with, as Go's
/// `FlagSet.Parse` does: up to the first argument that is no flag, or up
/// to `--`.
pub fn parse<'a>(flags: &'static [Flag], args: &[&'a str]) -> Parsed<'a> {
    let mut set = Vec::new();
    let mut at = 0;
    let failure = loop {
        match step(flags, args.get(at..).unwrap_or_default()) {
            Step::Flag(assigned, taken) => {
                set.push(assigned);
                at += taken;
            }
            Step::Over(taken) => {
                at += taken;
                break None;
            }
            Step::Failed(failure) => break Some(failure),
        }
    };
    let rest = args.get(at..).unwrap_or_default().to_vec();
    Parsed { set, rest, failure }
}

/// Reads one flag from the start of `args`. Go's `FlagSet.parseOne`.
fn step<'a>(flags: &'static [Flag], args: &[&'a str]) -> Step<'a> {
    let Some((&arg, after)) = args.split_first() else {
        return Step::Over(0);
    };
    if arg.len() < 2 || !arg.starts_with('-') {
        return Step::Over(0);
    }
    if arg == "--" {
        return Step::Over(1);
    }
    let body = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-'));
    let body = body.unwrap_or(arg);
    if body.is_empty() || body.starts_with(['-', '=']) {
        return Step::Failed(Failure::Wrong(format!("bad flag syntax: {arg}")));
    }
    let (name, value) = match body.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (body, None),
    };
    let Some(flag) = flags.iter().find(|flag| flag.names.contains(&name)) else {
        if matches!(name, "help" | "h") {
            return Step::Failed(Failure::Help);
        }
        let wrong = format!("flag provided but not defined: -{name}");
        return Step::Failed(Failure::Wrong(wrong));
    };
    let next = after.first().copied();
    match assign(flag.kind, name, value, next) {
        Ok((value, taken)) => Step::Flag(Assigned { flag, name, value }, taken),
        Err(wrong) => Step::Failed(Failure::Wrong(wrong)),
    }
}

/// The value of a flag of `kind` given as `name`, and how many arguments
/// the flag takes. `value` is what follows `=`, if the flag has one, and
/// `next` is the argument after the flag.
fn assign<'a>(
    kind: Kind,
    name: &str,
    value: Option<&'a str>,
    next: Option<&'a str>,
) -> Result<(Value<'a>, usize), String> {
    if kind == Kind::Bool {
        let Some(value) = value else {
            return Ok((Value::Bool(true), 1));
        };
        let wrong = || {
            format!(
                "invalid boolean value {} for -{name}: parse error",
                quote(value)
            )
        };
        return parse_bool(value)
            .map(|value| (Value::Bool(value), 1))
            .ok_or_else(wrong);
    }
    let taken = if value.is_some() { 1 } else { 2 };
    let Some(value) = value.or(next) else {
        return Err(format!("flag needs an argument: -{name}"));
    };
    if kind == Kind::Text {
        return Ok((Value::Text(value), taken));
    }
    let wrong = || {
        format!(
            "invalid value {} for flag -{name}: parse error",
            quote(value)
        )
    };
    let nanos = duration::parse(value).map_err(|_refusal| wrong())?;
    Ok((Value::Duration(nanos), taken))
}
