//! The edits of the fixes that `gopls.apply_fix` names: gopls's
//! `ApplyFix` and its table of fixers, as far as they are built.

use gosyntax::ast::Pos;

use super::super::File;
use super::{Unbuilt, invert, lines};

/// A change to the file of a fix: the bytes from `start` up to `end`
/// of the text that was checked become `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// Where the text it replaces starts.
    pub start: Pos,
    /// Where that text ends.
    pub end: Pos,
    /// The text that replaces it.
    pub new: String,
}

/// What a fixer gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fixed {
    /// The edits of the file, in gopls's order; none where the fixer
    /// found nothing to do.
    Edits(Vec<Edit>),
    /// gopls's error.
    Failed(String),
}

/// The names of gopls's fixers that are not built.
const UNBUILT: [&str; 11] = [
    "fillstruct",
    "extract_function",
    "extract_method",
    "extract_variable",
    "extract_variable_all",
    "inline_call",
    "inline_variable",
    "create_undeclared",
    "stub_missing_interface_method",
    "stub_missing_called_function",
    "unusedparams",
];

/// What gopls has for a fix of some name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixer {
    /// A fixer that is built.
    Built,
    /// A fixer that is not built.
    Unbuilt,
    /// No fixer: gopls fails.
    Unknown,
}

/// The fixers that are built.
const BUILT: [&str; 3] = ["split_lines", "join_lines", "invert_if_condition"];

/// What gopls has for the fix named `name`: a fixer in its table, or
/// the removal of unused parameters, which it makes apart.
#[must_use]
pub fn fixer(name: &str) -> Fixer {
    if BUILT.contains(&name) {
        Fixer::Built
    } else if UNBUILT.contains(&name) {
        Fixer::Unbuilt
    } else {
        Fixer::Unknown
    }
}

/// What the fixer named `name` makes of the selection `span` of
/// `file`, a file of a checked package.
///
/// # Errors
///
/// [`Unbuilt`] where gopls has the fixer and it is not built.
pub fn fixed(name: &str, file: &File, span: (Pos, Pos)) -> Result<Fixed, Unbuilt> {
    match name {
        "split_lines" => Ok(lines::relined(file, span, true)),
        "join_lines" => Ok(lines::relined(file, span, false)),
        "invert_if_condition" => Ok(invert::inverted(file, span)),
        _ if UNBUILT.contains(&name) => Err(Unbuilt("this fix")),
        _ => Ok(Fixed::Failed(format!(
            "no suggested fix function for {name}"
        ))),
    }
}
