//! The two directives with a grammar of their own: `replace`, Go's
//! `parseReplace`, and `retract`, Go's `parseVersionInterval`.

use std::path::MAIN_SEPARATOR;

use gosyntax::literal::quote_bytes;

use crate::collect::{Kind, Reason, Rules, Site, Verb};
use crate::modpath::{InvalidVersion, canonical_version, check_path_major, path_major};
use crate::rule::{File, ModVersion, Replace, Retract};
use crate::tree::{Run, Text};
use crate::word::is_directory_path;

const USAGE: &str = "usage: replace module/path [v1.2.3] => other/module v1.4\n\t or replace module/path [v1.2.3] => ../local/directory";

/// A `replace` line: a module, at a version or not, an arrow, and a
/// module version or a directory.
pub fn replace(rules: &mut Rules, site: Site) -> Result<(), Reason> {
    let args = site.args;
    let is_arrow = |at: usize| at < args.len() && rules.token_text(args.at(at)) == b"=>";
    let arrow = if is_arrow(1) { 1 } else { 2 };
    if !(arrow + 2..=arrow + 3).contains(&args.len()) || !is_arrow(arrow) {
        return Err(Reason::plain(USAGE));
    }
    let path = rules.string(args.at(0))?;
    if path_major(rules.found.syntax.text(path)).is_none() {
        return Err(Reason {
            directive: rules.directive(Verb::Replace, path),
            message: "invalid module path".to_owned(),
        });
    }
    let mut old = ModVersion {
        path,
        version: Text::default(),
    };
    if arrow == 2 {
        old.version = rules.version(Verb::Replace, path, args.at(1), true)?;
        rules.check_major(Verb::Replace, path, old.version)?;
    }
    let new = replacement(rules, args.skip(arrow + 1))?;
    let syntax = site.id;
    rules.found.replaces.push(Replace { old, new, syntax });
    Ok(())
}

/// What follows the arrow: a path and a version, or a directory.
fn replacement(rules: &mut Rules, args: Run) -> Result<ModVersion, Reason> {
    let path = rules.string(args.at(0))?;
    if args.len() == 2 {
        let version = rules.version(Verb::Replace, path, args.at(1), true)?;
        let text = rules.found.syntax.text(path);
        if is_directory_path(text) {
            let quoted = quote_bytes(text);
            let message = format!("replacement module directory path {quoted} cannot have version");
            return Err(Reason::plain(message));
        }
        return Ok(ModVersion { path, version });
    }
    let text = rules.found.syntax.text(path);
    let message = if !is_directory_path(text) {
        if text.contains(&b'@') {
            "replacement module must match format 'path version', not 'path@version'"
        } else {
            "replacement module without version must be directory path (rooted or starting with . or ..)"
        }
    } else if MAIN_SEPARATOR == '/' && text.contains(&b'\\') {
        "replacement directory appears to be Windows path (on a non-windows system)"
    } else {
        let version = Text::default();
        return Ok(ModVersion { path, version });
    };
    Err(Reason::plain(message))
}

/// A `retract` line: one version, or `[low, high]`, and nothing after.
/// The lax reading passes over a line whose versions it cannot read,
/// and over what follows them.
pub fn retract(rules: &mut Rules, site: Site, kind: Kind) -> Result<(), Reason> {
    let is_lax = kind == Kind::Lax;
    let mut rest = site.args;
    let (low, high) = match interval(rules, &mut rest) {
        Ok(bounds) => bounds,
        Err(_) if is_lax => return Ok(()),
        Err(reason) => return Err(reason),
    };
    if let Some(index) = rest.first().filter(|_| !is_lax) {
        let quoted = quote_bytes(rules.token_text(index));
        let message = format!("unexpected token after version: {quoted}");
        return Err(Reason::plain(message));
    }
    let syntax = site.id;
    rules.found.retracts.push(Retract { low, high, syntax });
    Ok(())
}

/// Reads a version or an interval off the front of `rest`.
fn interval(rules: &mut Rules, rest: &mut Run) -> Result<(Text, Text), Reason> {
    let opens = |rules: &Rules, index: usize, mark: &[u8]| rules.token_text(index) == mark;
    let first = rest.first().filter(|&index| !opens(rules, index, b"("));
    let first = first.ok_or_else(|| Reason::plain("expected '[' or version"))?;
    if !opens(rules, first, b"[") {
        let version = bound(rules, rest, "")?;
        return Ok((version, version));
    }
    *rest = rest.skip(1);
    let low = bound(rules, rest, "expected version after '['")?;
    mark(rules, rest, b",", "expected ',' after version")?;
    let high = bound(rules, rest, "expected version after ','")?;
    mark(rules, rest, b"]", "expected ']' after version")?;
    Ok((low, high))
}

/// Reads the version at the front of `rest`. `missing` is Go's message
/// when nothing is there.
fn bound(rules: &mut Rules, rest: &mut Run, missing: &str) -> Result<Text, Reason> {
    let index = rest.first().ok_or_else(|| Reason::plain(missing))?;
    *rest = rest.skip(1);
    rules.version(Verb::Retract, Text::default(), index, false)
}

/// Takes the token `mark` off the front of `rest`. `missing` is Go's
/// message when something else is there.
fn mark(rules: &Rules, rest: &mut Run, mark: &[u8], missing: &str) -> Result<(), Reason> {
    let found = rest
        .first()
        .is_some_and(|index| rules.token_text(index) == mark);
    if !found {
        return Err(Reason::plain(missing));
    }
    *rest = rest.skip(1);
    Ok(())
}

/// The version that the `go` command looks at where the `go.mod` file
/// of the module at `path` says `version`: for a module of `gopkg.in`,
/// what follows `-gopkgin-`, a form from before modules. It is `None`
/// for a version that is no text.
fn looked_at<'a>(path: &[u8], version: &'a [u8]) -> Option<&'a str> {
    let version = str::from_utf8(version).ok()?;
    let old_form = path
        .starts_with(b"gopkg.in/")
        .then(|| version.split_once("-gopkgin-"));
    Some(old_form.flatten().map_or(version, |(_, rest)| rest))
}

/// Whether `version` is written in full. The `go` command that reads a
/// `go.mod` file for a build asks a server what any other version is.
fn is_full(version: &str) -> bool {
    !version.is_empty() && canonical_version(version) == version
}

/// The version that the version fixer of the `go` command, Go's
/// `fixVersion`, makes of `version` of the module at `path`, as far as
/// it asks no server: for a module of `gopkg.in`, what [`looked_at`]
/// says, where that is written in full, and else `version` itself.
///
/// # Errors
///
/// The version the fixer looks at and why it refuses it: a path with
/// no major version that Go can read, or a version written in full
/// with another major version than the path.
pub fn fix_version<'v>(path: &[u8], version: &'v [u8]) -> Result<&'v [u8], InvalidVersion> {
    let looked = looked_at(path, version);
    let Some(major) = path_major(path) else {
        return Err(InvalidVersion {
            version: looked.map_or(version, str::as_bytes).into(),
            reason: format!("malformed module path {}", quote_bytes(path)).into(),
        });
    };
    match looked {
        Some(looked) if is_full(looked) => {
            check_path_major(looked, major)?;
            Ok(looked.as_bytes())
        }
        Some(_) | None => Ok(version),
    }
}

/// Why the `go` command refuses `version` of a `retract` directive of
/// the module at `module`: see [`fix_version`].
fn refused(rules: &Rules, module: Text, version: Text) -> Result<(), Reason> {
    let path = rules.found.syntax.text(module);
    match fix_version(path, rules.found.syntax.text(version)) {
        Ok(_) => Ok(()),
        Err(invalid) => Err(Reason {
            directive: rules.directive(Verb::Retract, module),
            message: invalid.to_string(),
        }),
    }
}

/// Go's `fixRetract` with the version fixer of the `go` command, which
/// reads the `go.mod` file of a main module that way: a `retract`
/// directive needs a module path, and its versions must have the major
/// version of that path. A version that the fixer would ask a server
/// about is passed over, see [`has_asked_retract`].
pub fn fix_retracts(rules: &mut Rules) {
    let module = rules.found.module.map(|module| module.value);
    let module = module.unwrap_or_default();
    for at in 0..rules.found.retracts.len() {
        let Some(&Retract { low, high, syntax }) = rules.found.retracts.get(at) else {
            return;
        };
        let Some(start) = rules.found.syntax.line(syntax).map(|line| line.start) else {
            continue;
        };
        if rules.found.syntax.text(module).is_empty() {
            let message = "no module directive found, so retract cannot be used";
            rules.fail(start, &Reason::plain(message));
            return;
        }
        let checked = refused(rules, module, low).and_then(|()| refused(rules, module, high));
        if let Err(reason) = checked {
            rules.fail(start, &reason);
        }
    }
}

/// Whether a `retract` directive of `file` names a version that the
/// `go` command asks a server about before it goes on.
pub fn has_asked_retract(file: &File) -> bool {
    let path = file.module.map(|module| file.syntax.text(module.value));
    let path = path.unwrap_or_default();
    let is_asked = |version: Text| !looked_at(path, file.syntax.text(version)).is_some_and(is_full);
    let mut retracts = file.retracts.iter();
    retracts.any(|retract| is_asked(retract.low) || is_asked(retract.high))
}
