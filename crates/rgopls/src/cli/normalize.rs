//! Go's `normalize`: which command an argument list names, and which of
//! the arguments are flags of the root command and which belong to the
//! command.

use gosyntax::literal::quote;

use super::command::{Command, Flag, Kind};
use super::table::commands::{ROOT, SERVE};

/// The command an argument list names, with the arguments sorted.
#[derive(Debug)]
pub struct Chosen<'a> {
    /// The command: `serve` when none is named.
    pub command: &'static Command,
    /// The flags of the root command, given before the command.
    pub global: Vec<&'a str>,
    /// The arguments of the command, its flags among them.
    pub args: Vec<&'a str>,
}

/// An argument list that names no command or puts a flag where it does
/// not go.
#[derive(Debug)]
pub struct Wrong {
    /// The command that was named, if the list got that far.
    pub command: Option<&'static Command>,
    /// What is wrong, in the words of gopls.
    pub message: String,
}

/// What the argument at the front of a list is.
enum Word {
    /// A flag of the root command or a call for help, with the number of
    /// arguments it takes.
    Global(usize),
    /// A flag of `serve` given before any command, likewise.
    Serve(usize),
    /// The arguments after this many belong to this command.
    Command(&'static Command, usize),
    /// Neither a flag nor a command: nothing after it is looked at.
    Other,
}

/// The name of the flag that `arg` gives: `arg` without one or two
/// leading dashes, up to `=`.
fn flag_name(arg: &str) -> &str {
    let clean = arg.strip_prefix('-').unwrap_or(arg);
    let clean = clean.strip_prefix('-').unwrap_or(clean);
    clean.split_once('=').map_or(clean, |(name, _)| name)
}

/// What the front of `args` is.
fn word(args: &[&str]) -> Result<Word, String> {
    let Some((&arg, after)) = args.split_first() else {
        return Ok(Word::Other);
    };
    if arg == "--" {
        let named = after.first().and_then(|name| ROOT.child(name));
        let word = named.map_or(Word::Command(&SERVE, 1), |command| {
            Word::Command(command, 2)
        });
        return Ok(word);
    }
    if arg == "-" || !arg.starts_with('-') {
        let word = ROOT
            .child(arg)
            .map_or(Word::Other, |command| Word::Command(command, 1));
        return Ok(word);
    }
    let name = flag_name(arg);
    if matches!(name, "h" | "help") {
        return Ok(Word::Global(1));
    }
    let taken = |flag: &Flag| {
        if arg.contains('=') || flag.kind == Kind::Bool {
            Ok(1)
        } else if after.is_empty() {
            Err(format!("flag needs an argument: -{name}"))
        } else {
            Ok(2)
        }
    };
    if let Some(flag) = ROOT.flag(name) {
        return taken(flag).map(Word::Global);
    }
    if let Some(flag) = SERVE.flag(name) {
        return taken(flag).map(Word::Serve);
    }
    Err(format!("unknown flag: {arg}"))
}

/// Finds the command that `args` name and sorts the arguments, without
/// reading the value of any flag.
///
/// For the editors that start gopls with the flags of `serve` and no
/// command, such flags may come before the command, as long as the
/// command is `serve` or left out.
///
/// # Errors
///
/// Returns what is wrong when an argument is neither a known flag nor a
/// command, when a flag is the last argument and needs a value, and when
/// a flag of `serve` comes before another command.
pub fn normalize<'a>(args: &[&'a str]) -> Result<Chosen<'a>, Wrong> {
    let wrong = |message| Wrong {
        command: None,
        message,
    };
    let mut global = Vec::new();
    let mut early = Vec::new();
    let mut at = 0;
    let found = loop {
        let rest = args.get(at..).unwrap_or_default();
        let (list, taken) = match word(rest).map_err(wrong)? {
            Word::Global(taken) => (&mut global, taken),
            Word::Serve(taken) => (&mut early, taken),
            Word::Command(command, taken) => break Some((command, taken)),
            Word::Other => break None,
        };
        list.extend_from_slice(rest.get(..taken).unwrap_or_default());
        at += taken;
    };
    let Some((command, taken)) = found else {
        if let Some(arg) = args.get(at) {
            return Err(wrong(format!("unknown command {}", quote(arg))));
        }
        return Ok(Chosen {
            command: &SERVE,
            global,
            args: early,
        });
    };
    let after = args.get(at + taken..).unwrap_or_default();
    if command.name == SERVE.name {
        early.extend_from_slice(after);
        return Ok(Chosen {
            command,
            global,
            args: early,
        });
    }
    let Some(first) = early.first() else {
        return Ok(Chosen {
            command,
            global,
            args: after.to_vec(),
        });
    };
    let name = flag_name(first);
    let message = if command.flag(name).is_some() {
        format!(
            "flag -{name} must be placed after the command {}",
            command.name
        )
    } else {
        // gopls looks for the first command with the flag. That is
        // `serve`: only its flags are held back, and it is the first.
        format!("flag -{name} belongs to subcommand {}", SERVE.name)
    };
    Err(Wrong {
        command: Some(command),
        message,
    })
}
