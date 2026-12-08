//! The static checks clippy cannot express. Each submodule is one check and
//! reports [`Violation`]s; `CLAUDE.md` in this directory lists them.

mod context;
mod duplicates;
mod escape_hatches;
mod manifests;
mod size;
mod tooling;

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::lexer::{self, Tokens};
use crate::workspace::Workspace;

/// One broken rule, at one place.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    path: PathBuf,
    line: usize,
    check: &'static str,
    message: String,
}

impl Violation {
    fn new(path: &Path, line: usize, check: &'static str, message: String) -> Self {
        Self {
            path: path.to_path_buf(),
            line,
            check,
            message,
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            path,
            line,
            check,
            message,
        } = self;
        write!(f, "{}:{line}: [{check}] {message}", path.display())
    }
}

/// A lexed Rust source file.
#[derive(Debug)]
struct RustFile<'src> {
    path: &'src Path,
    text: &'src str,
    tokens: Tokens<'src>,
}

/// Runs every check and returns the violations in a stable order.
pub fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let is_rust = |path: &&PathBuf| path.extension() == Some(OsStr::new("rs"));
    let paths: Vec<&PathBuf> = workspace.files().iter().filter(is_rust).collect();
    let texts = paths
        .iter()
        .map(|path| workspace.read(path))
        .collect::<Result<Vec<_>, _>>()?;
    let files: Vec<RustFile<'_>> = paths
        .iter()
        .zip(&texts)
        .map(|(path, text)| RustFile {
            path,
            text,
            tokens: lexer::lex(text),
        })
        .collect();

    let mut violations = duplicates::scan(&files);
    for file in &files {
        violations.extend(escape_hatches::scan(file));
        violations.extend(size::scan(file));
    }
    violations.extend(manifests::scan(workspace)?);
    violations.extend(tooling::scan(workspace)?);
    violations.extend(context::scan(workspace)?);
    violations.sort();
    Ok(violations)
}

#[cfg(test)]
mod testing {
    //! Helpers shared by the checks' tests.

    use std::path::Path;

    use super::{RustFile, Violation};
    use crate::lexer;

    /// Lexes `text` as if it were the file at `path`.
    pub fn rust_file<'src>(path: &'src str, text: &'src str) -> RustFile<'src> {
        RustFile {
            path: Path::new(path),
            text,
            tokens: lexer::lex(text),
        }
    }

    /// The line of each violation, in order.
    pub fn lines(violations: &[Violation]) -> Vec<usize> {
        violations.iter().map(|violation| violation.line).collect()
    }
}
