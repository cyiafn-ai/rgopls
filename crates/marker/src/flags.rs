//! The flags of a test: the words of its `flags` file, read as Go's `flag`
//! package reads a command line.

use std::error::Error;
use std::fmt;

/// A flag whose value is a text. The last one written counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// `-min_go`: the oldest Go, as `go1.N`, the test runs with.
    MinGo,
    /// `-max_go`: the newest Go the test runs with.
    MaxGo,
    /// `-min_go_command`: the oldest `go` command the test runs with.
    MinGoCommand,
    /// `-max_go_command`: the newest `go` command the test runs with.
    MaxGoCommand,
}

/// A flag whose value is a list separated by commas. Writing it again adds
/// to the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// `-write_sumfile`: the directories to write a `go.sum` in.
    WriteSumfile,
    /// `-skip_goos`: the operating systems the test does not run on.
    SkipGoos,
    /// `-skip_goarch`: the architectures the test does not run on.
    SkipGoarch,
}

/// A flag that is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// `-cgo`: the test needs cgo.
    Cgo,
    /// `-ignore_extra_diags`: a diagnostic no note asks for is not a
    /// failure.
    IgnoreExtraDiags,
    /// `-filter_builtins`: builtins are left out of completion results. On
    /// unless turned off.
    FilterBuiltins,
    /// `-filter_keywords`: keywords are left out of completion results. On
    /// unless turned off.
    FilterKeywords,
    /// `-errors_ok`: the server may log errors.
    ErrorsOk,
    /// `-mcp`: the test also starts the model context protocol server.
    Mcp,
}

impl Switch {
    /// Whether the switch is on in a test that does not write it.
    const fn by_default(self) -> bool {
        matches!(self, Self::FilterBuiltins | Self::FilterKeywords)
    }
}

/// Any flag.
#[derive(Clone, Copy)]
enum Flag {
    Text(Text),
    List(List),
    Switch(Switch),
}

/// The flag written `-name`.
fn flag_named(name: &str) -> Option<Flag> {
    Some(match name {
        "min_go" => Flag::Text(Text::MinGo),
        "max_go" => Flag::Text(Text::MaxGo),
        "min_go_command" => Flag::Text(Text::MinGoCommand),
        "max_go_command" => Flag::Text(Text::MaxGoCommand),
        "write_sumfile" => Flag::List(List::WriteSumfile),
        "skip_goos" => Flag::List(List::SkipGoos),
        "skip_goarch" => Flag::List(List::SkipGoarch),
        "cgo" => Flag::Switch(Switch::Cgo),
        "ignore_extra_diags" => Flag::Switch(Switch::IgnoreExtraDiags),
        "filter_builtins" => Flag::Switch(Switch::FilterBuiltins),
        "filter_keywords" => Flag::Switch(Switch::FilterKeywords),
        "errors_ok" => Flag::Switch(Switch::ErrorsOk),
        "mcp" => Flag::Switch(Switch::Mcp),
        _ => return None,
    })
}

/// What Go's `strconv.ParseBool` makes of `text`.
fn parse_bool(text: &str) -> Option<bool> {
    match text {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Some(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}

/// Why the words of a `flags` file are not flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlagError {
    /// No flag has this name.
    Undefined(Box<str>),
    /// The switch of this name was given a value that is not a boolean.
    Boolean(Box<str>),
    /// The flag of this name is the last word and has no value.
    NoValue(Box<str>),
    /// This word is not a flag or follows `--`.
    Surplus(Box<str>),
}

impl fmt::Display for FlagError {
    /// Writes the error much as Go's `flag` package does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undefined(name) => write!(f, "flag provided but not defined: -{name}"),
            Self::Boolean(name) => write!(f, "invalid boolean value for -{name}"),
            Self::NoValue(name) => write!(f, "flag needs an argument: -{name}"),
            Self::Surplus(word) => write!(f, "surplus arguments after flags: {word}"),
        }
    }
}

impl Error for FlagError {}

/// One flag as written, with its value.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Setting {
    Text(Text, String),
    Item(List, String),
    Switch(Switch, bool),
}

/// A word of the file split into the name of a flag and the value after
/// its `=`.
struct Word<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

/// The flag a word spells, `None` for the `--` that ends the flags. A word
/// such as `---x` or `-=x`, which Go calls bad syntax, comes out as a flag
/// with a name that no flag has.
fn flag_word(word: &str) -> Result<Option<Word<'_>>, FlagError> {
    let Some(name) = word.strip_prefix('-').filter(|name| !name.is_empty()) else {
        return Err(FlagError::Surplus(word.into()));
    };
    let name = name.strip_prefix('-').unwrap_or(name);
    if name.is_empty() {
        return Ok(None);
    }
    Ok(Some(match name.split_once('=') {
        Some((name, value)) => Word {
            name,
            value: Some(value),
        },
        None => Word { name, value: None },
    }))
}

/// Adds the flag named `name` with the value `value` to `settings`.
fn set(
    settings: &mut Vec<Setting>,
    flag: Flag,
    name: &str,
    value: Option<&str>,
) -> Result<(), FlagError> {
    let given = value.ok_or_else(|| FlagError::NoValue(name.into()));
    match flag {
        Flag::Switch(switch) => {
            let on = value.map_or(Some(true), parse_bool);
            let on = on.ok_or_else(|| FlagError::Boolean(name.into()))?;
            settings.push(Setting::Switch(switch, on));
        }
        Flag::Text(text) => settings.push(Setting::Text(text, given?.to_owned())),
        Flag::List(list) => {
            let value = given?;
            let items = value.split(',').filter(|_| !value.is_empty());
            settings.extend(items.map(|item| Setting::Item(list, item.to_owned())));
        }
    }
    Ok(())
}

/// The flags of a test.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// The flags in the order written.
    settings: Vec<Setting>,
}

impl Flags {
    /// The flags that the text of a `flags` file sets: its words are a
    /// command line for Go's `flag` package.
    ///
    /// # Errors
    ///
    /// When a word is not a flag this crate knows, a flag has no value or a
    /// switch has one that is not a boolean.
    pub fn parse(text: &[u8]) -> Result<Self, FlagError> {
        let words: Vec<_> = gounicode::fields(text).map(gounicode::lossy).collect();
        let mut words = words.iter().map(AsRef::as_ref);
        let mut settings = Vec::new();
        while let Some(word) = words.next() {
            let Some(Word { name, value }) = flag_word(word)? else {
                break;
            };
            let flag = flag_named(name).ok_or_else(|| FlagError::Undefined(name.into()))?;
            // Only a switch can stand alone: any other flag without a `=`
            // takes the next word, whatever it is.
            let value = match flag {
                Flag::Switch(_) => value,
                Flag::Text(_) | Flag::List(_) => value.or_else(|| words.next()),
            };
            set(&mut settings, flag, name, value)?;
        }
        // A word is left only after the `--` that ends the flags, and a
        // test has nothing but flags.
        let extra = words.next();
        extra.map_or(Ok(Self { settings }), |extra| {
            Err(FlagError::Surplus(extra.into()))
        })
    }

    /// The value of a text flag, empty when the test does not write it.
    #[must_use]
    pub fn text(&self, flag: Text) -> &str {
        let found = self
            .settings
            .iter()
            .rev()
            .find_map(|setting| match setting {
                Setting::Text(text, value) if *text == flag => Some(value.as_str()),
                Setting::Text(..) | Setting::Item(..) | Setting::Switch(..) => None,
            });
        found.unwrap_or_default()
    }

    /// The items of a list flag, in the order written.
    pub fn list(&self, flag: List) -> impl Iterator<Item = &str> {
        self.settings
            .iter()
            .filter_map(move |setting| match setting {
                Setting::Item(list, item) if *list == flag => Some(item.as_str()),
                Setting::Text(..) | Setting::Item(..) | Setting::Switch(..) => None,
            })
    }

    /// Whether a switch is on.
    #[must_use]
    pub fn is_on(&self, flag: Switch) -> bool {
        let found = self
            .settings
            .iter()
            .rev()
            .find_map(|setting| match setting {
                Setting::Switch(switch, on) if *switch == flag => Some(*on),
                Setting::Text(..) | Setting::Item(..) | Setting::Switch(..) => None,
            });
        found.unwrap_or_else(|| flag.by_default())
    }
}
