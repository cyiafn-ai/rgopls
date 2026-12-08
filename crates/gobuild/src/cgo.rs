//! The `#cgo` lines above `import "C"`: Go's `saveCgo`, as far as it can
//! fail.
//!
//! Go collects the compiler and linker flags of these lines. `go list`
//! prints them only when asked, and gopls does not ask, so here the lines
//! are only checked: a wrong one makes its file invalid.

use std::mem::take;

use super::context::Context;

/// What is wrong with a `#cgo` line. Each holds what Go prints after the
/// file name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CgoFault {
    /// The line has no colon, no verb, or a quote or escape that does not
    /// end. It holds the line.
    Line(Box<str>),
    /// An argument has a character that is not safe to hand to a
    /// compiler. It holds the argument.
    Argument(Box<str>),
    /// The verb is none of `CFLAGS`, `LDFLAGS` and so on. It holds the
    /// line.
    Verb(Box<str>),
}

impl CgoFault {
    /// Go's error for the file it shows as `file`.
    #[must_use]
    pub fn message(&self, file: &str) -> String {
        match self {
            Self::Line(line) => format!("{file}: invalid #cgo line: {line}"),
            Self::Argument(argument) => format!("{file}: malformed #cgo argument: {argument}"),
            Self::Verb(line) => format!("{file}: invalid #cgo verb: {line}"),
        }
    }
}

/// Splits `text` at white space outside quotes: Go's `splitQuoted`. A
/// backslash takes the next character as it is. `None` means that a quote
/// or a backslash is left open.
fn split_quoted(text: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut arg = String::new();
    let mut escaped = false;
    // Whether the argument had a quote, so that it counts when empty.
    let mut quoted = false;
    let mut open = None;
    for ch in text.chars() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
            continue;
        } else if let Some(quote) = open {
            if ch == quote {
                open = None;
                continue;
            }
        } else if ch == '"' || ch == '\'' {
            quoted = true;
            open = Some(ch);
            continue;
        } else if ch.is_whitespace() {
            if quoted || !arg.is_empty() {
                quoted = false;
                args.push(take(&mut arg));
            }
            continue;
        }
        arg.push(ch);
    }
    if quoted || !arg.is_empty() {
        args.push(arg);
    }
    (open.is_none() && !escaped).then_some(args)
}

/// Whether `text` is safe as part of a command line: Go's `safeCgoName`.
/// Every character that is not ASCII is.
fn is_safe(text: &str) -> bool {
    const SAFE: &[u8] = b"+-.,/=_:$@%! ~^";
    let safe = |byte: u8| !byte.is_ascii() || byte.is_ascii_alphanumeric() || SAFE.contains(&byte);
    !text.is_empty() && text.bytes().all(safe)
}

/// `arg` with `dir` for each `${SRCDIR}`, or the same as an error when
/// the result is not safe: Go's `expandSrcDir`. An argument that names
/// the directory is safe only when the name of the directory is.
fn expand_src_dir(arg: &str, dir: &str) -> Result<String, String> {
    let chunks: Vec<&str> = arg.split("${SRCDIR}").collect();
    let expanded = chunks.join(dir);
    let safe = if chunks.len() < 2 {
        is_safe(arg)
    } else {
        let chunks_safe = chunks
            .iter()
            .all(|chunk| chunk.is_empty() || is_safe(chunk));
        chunks_safe && is_safe(dir)
    };
    if safe { Ok(expanded) } else { Err(expanded) }
}

/// Checks the arguments of a `#cgo` line, which is `shown` in an error,
/// for a package in `dir`.
fn check_args(args: &str, shown: &str, dir: &str) -> Result<(), CgoFault> {
    let args = split_quoted(args).ok_or_else(|| CgoFault::Line(shown.into()))?;
    for arg in args {
        expand_src_dir(&arg, dir).map_err(|expanded| CgoFault::Argument(expanded.into()))?;
    }
    Ok(())
}

/// Checks one `#cgo` line for a package in `dir`. `trimmed` says that an
/// error shows the line without the white space around it, as Go's module
/// index does.
fn check_line(context: &Context, dir: &str, line: &str, trimmed: bool) -> Result<(), CgoFault> {
    let shown = if trimmed { line.trim() } else { line };
    let line = line.trim();
    let mut words = line.split_whitespace();
    if let (Some(_), Some("nocallback" | "noescape"), Some(_), None) =
        (words.next(), words.next(), words.next(), words.next())
    {
        return Ok(());
    }
    let wrong_line = || CgoFault::Line(shown.into());
    let after_cgo = line.strip_prefix("#cgo").unwrap_or(line);
    let (before_colon, args) = after_cgo.split_once(':').ok_or_else(wrong_line)?;
    let words: Vec<&str> = before_colon.split_whitespace().collect();
    let (&verb, conditions) = words.split_last().ok_or_else(wrong_line)?;
    let for_this_build = conditions.is_empty()
        || conditions
            .iter()
            .any(|condition| context.match_auto(condition));
    if !for_this_build {
        return Ok(());
    }
    check_args(args, shown, dir)?;
    if matches!(
        verb,
        "CFLAGS" | "CPPFLAGS" | "CXXFLAGS" | "FFLAGS" | "LDFLAGS" | "pkg-config"
    ) {
        Ok(())
    } else {
        Err(CgoFault::Verb(shown.into()))
    }
}

/// Checks the `#cgo` lines of a file of the package in `dir`, as
/// [`super::GoFile::cgo`] has them: Go's `saveCgo`.
///
/// # Errors
///
/// The first line that is wrong. A line for another build is not looked
/// at past its conditions.
pub fn check<'a, I>(context: &Context, dir: &str, lines: I, trimmed: bool) -> Result<(), CgoFault>
where
    I: IntoIterator<Item = &'a str>,
{
    lines
        .into_iter()
        .try_for_each(|line| check_line(context, dir, line, trimmed))
}
