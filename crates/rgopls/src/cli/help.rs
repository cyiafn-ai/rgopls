//! The help of a command, as gopls prints it.

use gosyntax::literal::quote;

use super::command::{Command, Flag, Kind};
use super::flags::Parsed;
use super::table::commands::VERBOSE;

/// The short form: what the command does and how to call it. Go's
/// `printCommandHelp`.
pub fn usage(command: &Command) -> String {
    if command.is_root() {
        return "Usage:\n  gopls help [<subject>]\n".into();
    }
    let below = command.path.trim_start_matches("gopls ");
    let mut text = format!("{}\n\nUsage:\n  gopls [flags] {below}", command.short);
    if !command.usage.is_empty() {
        text.push(' ');
        text.push_str(command.usage);
    }
    text.push('\n');
    text
}

/// The long form, with the flags. Go's `printHelp`.
///
/// The help of the root command depends on its flags. With `verbose`, it
/// also lists the commands for internal use. After `gopls help`, the
/// flags `given` before it show their values as the defaults, because
/// gopls describes its flags a second time once they are set.
pub fn help(command: &Command, verbose: bool, given: Option<&Parsed<'_>>) -> String {
    let root = command.is_root();
    let mut text = if root { String::new() } else { usage(command) };
    text.push_str(if root && verbose {
        VERBOSE
    } else {
        command.detail
    });
    defaults(&mut text, command.flags, given);
    text.push_str(command.tail);
    text
}

/// Adds a description of each flag to `text`. Go's `printFlagDefaults`.
fn defaults(text: &mut String, flags: &[Flag], given: Option<&Parsed<'_>>) {
    for flag in flags {
        let mut line = format!("  -{}", flag.names.join(",-"));
        let (value, zero) = match flag.kind {
            Kind::Bool => ("", "false"),
            Kind::Text => ("=string", ""),
            Kind::Duration => ("=duration", "0s"),
        };
        line.push_str(value);
        // A flag as short as `-x` has its help on the same line.
        line.push_str(if line.len() <= 4 { "\t" } else { "\n    \t" });
        line.push_str(&flag.help.replace('\n', "\n    \t"));
        let last = given.and_then(|given| given.last(flag));
        let default = last.map_or_else(|| flag.default.to_owned(), |last| last.to_string());
        if default != zero {
            let default = if flag.kind == Kind::Text {
                quote(&default)
            } else {
                default
            };
            line = format!("{line} (default {default})");
        }
        line.push('\n');
        text.push_str(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::super::command::{Flag, Kind};
    use super::defaults;

    /// No flag of gopls is as short as the `-x` that Go's `flag` package
    /// describes on one line, so the table does not show this.
    #[test]
    fn a_flag_of_one_letter_has_its_help_on_the_same_line() {
        let flag = |names, kind| Flag {
            names,
            kind,
            default: "false",
            help: "is short",
        };
        let flags = [flag(&["x"], Kind::Bool), flag(&["xy"], Kind::Bool)];
        let mut text = String::new();
        defaults(&mut text, &flags, None);
        assert_eq!(text, "  -x\tis short\n  -xy\n    \tis short\n");
    }
}
