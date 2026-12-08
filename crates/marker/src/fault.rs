//! The error an archive that is not a marker test is reported with.

use std::error::Error;
use std::fmt;

use expect::ParseError;

use crate::flags::FlagError;

/// Why an archive is not a marker test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The archive has no `-- name --` line.
    NoSections,
    /// The text before the first file has a line that starts with `-- `.
    HeaderInComment,
    /// Two files have this name.
    DuplicateSection(Box<str>),
    /// `settings.json` is not a JSON object. This is why.
    Settings(Box<str>),
    /// This word of the `env` file has no `=`.
    Env(Box<str>),
    /// The notes of a file cannot be read.
    Notes {
        /// The name of the file.
        file: Box<str>,
        /// What is wrong with it.
        error: ParseError,
    },
    /// A file has `// @`, which is a note that Go does not read.
    SpaceBeforeNote {
        /// The name of the file.
        file: Box<str>,
        /// The line, from 1.
        line: usize,
    },
    /// A `go.mod` names its module `testdata`, which `go list` cannot load.
    ModuleTestdata,
    /// The `flags` file is not a list of flags.
    Flags(FlagError),
}

impl fmt::Display for LoadError {
    /// Writes the error much as upstream's marker runner does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSections => f.write_str("txtar file has no '-- filename --' sections"),
            Self::HeaderInComment => f.write_str("ill-formed '-- filename --' header in comment"),
            Self::DuplicateSection(name) => write!(f, "duplicate archive section \"{name}\""),
            Self::Settings(why) => write!(f, "settings.json: {why}"),
            Self::Env(word) => {
                write!(f, "env vars must be formatted as var=value, got \"{word}\"")
            }
            Self::Notes { file, error } => write!(f, "parsing notes in \"{file}\": {error}"),
            Self::SpaceBeforeNote { file, line } => {
                write!(f, "{file}:{line}: unwanted space before marker (// @)")
            }
            Self::ModuleTestdata => f.write_str("'testdata' is not a valid module name"),
            Self::Flags(error) => write!(f, "parsing flags: {error}"),
        }
    }
}

impl Error for LoadError {}
