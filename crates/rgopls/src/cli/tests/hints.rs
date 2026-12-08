//! The hint for a flag in the wrong place, for a tree of commands that
//! gopls does not have: two commands above the one that got the flag,
//! both with a flag of that name.

use super::super::{Command, Flag, Kind, placed};

/// A flag called `-x`.
const FLAG: Flag = Flag {
    names: &["x"],
    kind: Kind::Bool,
    default: "false",
    help: "",
};

/// A command called `name` with `flags`.
const fn command(name: &'static str, flags: &'static [Flag]) -> Command {
    Command {
        name,
        path: name,
        usage: "",
        short: "",
        detail: "",
        tail: "",
        flags,
        children: &[],
    }
}

#[test]
fn the_nearest_command_above_owns_a_misplaced_flag() {
    let (outer, inner) = (command("outer", &[FLAG]), command("inner", &[FLAG]));
    let wrong = || "flag provided but not defined: -x".to_owned();
    let hint = placed(&command("last", &[]), &[&outer, &inner], wrong());
    assert_eq!(
        hint,
        "flag -x must be placed before subcommand last (after inner)"
    );
    let hint = placed(
        &command("last", &[]),
        &[&outer, &command("inner", &[])],
        wrong(),
    );
    assert_eq!(
        hint,
        "flag -x must be placed before subcommand last (after outer)"
    );
    assert_eq!(placed(&command("last", &[]), &[], wrong()), wrong());
}
