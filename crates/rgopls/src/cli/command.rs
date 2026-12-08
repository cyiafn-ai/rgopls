//! What a command is: its names, its help and its flags, as gopls has
//! them. `table` holds the commands themselves.

/// What kind of value a flag takes, which is the type that holds it in
/// Go's `flag` package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `true` or `false`. The flag alone means `true`.
    Bool,
    /// Any text.
    Text,
    /// A length of time such as `1m30s`.
    Duration,
}

/// One flag of a command.
#[derive(Clone, Copy, Debug)]
pub struct Flag {
    /// Every name the flag goes by, shortest first.
    pub names: &'static [&'static str],
    /// The kind of value it takes.
    pub kind: Kind,
    /// The value it has when it is not given, as Go prints it.
    pub default: &'static str,
    /// What the help says about it.
    pub help: &'static str,
}

/// One command of the command line, or the root of them all.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    /// The word that selects it.
    pub name: &'static str,
    /// The name with the names of the commands above it, as errors and
    /// help show it: `gopls remote sessions`.
    pub path: &'static str,
    /// The arguments it takes, for the usage line.
    pub usage: &'static str,
    /// What it does, in one line.
    pub short: &'static str,
    /// What its help says after the usage line and before the flags.
    pub detail: &'static str,
    /// What its help says after the flags.
    pub tail: &'static str,
    /// Its flags, sorted by their first name.
    pub flags: &'static [Flag],
    /// The commands under it.
    pub children: &'static [Self],
}

impl Command {
    /// Whether this is the root command and not a command under it.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.path == self.name
    }

    /// The flag of this command that goes by `name`.
    #[must_use]
    pub fn flag(&self, name: &str) -> Option<&'static Flag> {
        self.flags.iter().find(|flag| flag.names.contains(&name))
    }

    /// The command directly under this one that `name` selects.
    #[must_use]
    pub fn child(&self, name: &str) -> Option<&'static Self> {
        self.children.iter().find(|child| child.name == name)
    }
}
