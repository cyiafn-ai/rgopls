//! The command line of gopls: which command an argument list runs, with
//! which flags, or what gopls prints instead of running one.

mod command;
mod flags;
mod help;
mod normalize;
mod table;
#[cfg(test)]
mod tests;

pub use command::{Command, Flag, Kind};
pub use flags::{Assigned, Value};

pub use table::commands::ROOT;

use flags::{Failure, Parsed};

/// What to print when no command runs, and the exit code.
#[derive(Debug, PartialEq, Eq)]
pub struct Exit {
    /// The exit code: 0 after help that was asked for, 2 after a mistake.
    pub code: u8,
    /// The text for the standard output.
    pub out: String,
    /// The text for the standard error.
    pub err: String,
}

/// A command to run.
#[derive(Debug)]
pub struct Run<'a> {
    /// The command.
    pub command: &'static Command,
    /// The flags that were given: those of the root command, then those
    /// of the commands down to this one.
    pub flags: Vec<Assigned<'a>>,
    /// The arguments left for the command.
    pub args: Vec<&'a str>,
}

impl Run<'_> {
    /// Whether the flag that goes by `name` was set to true, under any
    /// of its names.
    #[must_use]
    pub fn is_on(&self, name: &str) -> bool {
        let is_on = |given: &Assigned<'_>| {
            given.flag.names.contains(&name) && given.value == Value::Bool(true)
        };
        self.flags.iter().any(is_on)
    }
}

/// The exit where gopls would do `what`, a command or a flag, that is
/// not built here.
#[must_use]
pub fn not_built(what: &str) -> Exit {
    Exit {
        code: 1,
        out: String::new(),
        err: format!("rgopls: {what} is not built yet\n"),
    }
}

/// The exit after a mistake: `message` behind `prefix`, then how to call
/// `command`.
fn refused(prefix: &str, command: &Command, message: &str) -> Exit {
    let err = format!("{prefix}: {message}\n{}", help::usage(command));
    Exit {
        code: 2,
        out: String::new(),
        err,
    }
}

/// The exit when `command` was chosen and then refuses its arguments
/// with `message`, which is what gopls's `commandLineErrorf` leads to.
#[must_use]
pub fn refuse(command: &Command, message: &str) -> Exit {
    refused("gopls", command, message)
}

/// What gopls says about a flag that a command does not have, where
/// `wrong` is the error of Go's `flag` package. A flag of one of the
/// commands `above` it, the root first, gets a hint where it goes.
fn placed(command: &Command, above: &[&Command], wrong: String) -> String {
    let Some(name) = wrong.strip_prefix("flag provided but not defined: -") else {
        return wrong;
    };
    let Some(owner) = above.iter().rev().find(|owner| owner.flag(name).is_some()) else {
        return wrong;
    };
    let (last, owner) = (command.name, owner.name);
    format!("flag -{name} must be placed before subcommand {last} (after {owner})")
}

/// Whether the flags of the root command in `global` ask for verbose
/// output: `-v` or `-vv`.
fn is_verbose(global: &Parsed<'_>) -> bool {
    let is_on = |name| ROOT.flag(name).is_some_and(|flag| global.is_on(flag));
    is_on("v") || is_on("vv")
}

/// Reads the flags of `command` that `args` start with. Go's
/// `parseFlags`. `above` are the commands from the root down to the one
/// that `command` is under.
fn read<'a>(
    command: &'static Command,
    above: &[&Command],
    args: &[&'a str],
) -> Result<Parsed<'a>, Exit> {
    let mut parsed = flags::parse(command.flags, args);
    match parsed.failure.take() {
        None => Ok(parsed),
        Some(Failure::Help) => {
            let out = help::help(command, is_verbose(&parsed), None);
            Err(Exit {
                code: 0,
                out,
                err: String::new(),
            })
        }
        Some(Failure::Wrong(wrong)) => Err(refused(
            command.path,
            command,
            &placed(command, above, wrong),
        )),
    }
}

/// What `gopls help` prints for the command that `words` name from the
/// root down.
fn asked(help: &Command, words: &[&str], global: &Parsed<'_>) -> Exit {
    let mut target = &ROOT;
    for (at, word) in words.iter().enumerate() {
        let Some(child) = target.child(word) else {
            let named = words.get(..=at).unwrap_or_default().join(" ");
            return refused("gopls", help, &format!("no such subcommand: {named}"));
        };
        target = child;
    }
    let out = help::help(target, is_verbose(global), Some(global));
    Exit {
        code: 0,
        out,
        err: String::new(),
    }
}

/// Decides what the arguments of the program ask for, as the first half
/// of gopls's `Main` does: everything before a command runs.
///
/// # Errors
///
/// Returns what to print and the exit code when no command is to run:
/// after a call for help, which is no failure, and after a mistake in the
/// arguments.
pub fn decide<'a>(args: &[&'a str]) -> Result<Run<'a>, Exit> {
    let chosen = normalize::normalize(args).map_err(|wrong| {
        let command = wrong.command.unwrap_or(&ROOT);
        refused(command.path, command, &wrong.message)
    })?;
    let global = read(&ROOT, &[], &chosen.global)?;
    let mut flags = global.settled();
    let (mut command, mut args) = (chosen.command, chosen.args);
    let mut above = vec![&ROOT];
    loop {
        let own = read(command, &above, &args)?;
        if command.path == "gopls help" {
            return Err(asked(command, &own.rest, &global));
        }
        flags.append(&mut own.settled());
        if command.children.is_empty() {
            return Ok(Run {
                command,
                flags,
                args: own.rest,
            });
        }
        let Some((name, after)) = own.rest.split_first() else {
            return Err(refused("gopls", command, "must provide subcommand"));
        };
        let Some(child) = command.child(name) else {
            return Err(refused(
                "gopls",
                command,
                &format!("unknown subcommand {name}"),
            ));
        };
        above.push(command);
        command = child;
        args = after.to_vec();
    }
}
