//! The two directives with a grammar of their own: `replace`, Go's
//! `parseReplace`, and `retract`, Go's `parseVersionInterval`.

use std::path::MAIN_SEPARATOR;

use gosyntax::literal::quote_bytes;

use crate::collect::{Reason, Rules, Site, Verb};
use crate::modpath::path_major;
use crate::rule::{ModVersion, Replace, Retract};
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
pub fn retract(rules: &mut Rules, site: Site) -> Result<(), Reason> {
    let mut rest = site.args;
    let (low, high) = interval(rules, &mut rest)?;
    if let Some(index) = rest.first() {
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
