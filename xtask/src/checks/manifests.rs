//! Keeps the lint policy and the dependency policy from being loosened in a
//! manifest: no lint may be relaxed, every crate inherits the workspace lints,
//! and every package in `Cargo.lock` is ours or explicitly approved.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::Path;

use super::Violation;
use crate::workspace::Workspace;

/// The name of this check in reports.
const CHECK: &str = "manifest";
/// The workspace manifest, which owns the lint configuration.
const ROOT_MANIFEST: &str = "Cargo.toml";
/// The resolved dependency graph.
const LOCKFILE: &str = "Cargo.lock";
/// One external crate name per line; `#` starts a comment.
const APPROVED_DEPENDENCIES: &str = "approved-dependencies.txt";

pub fn scan(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    let mut local_packages = BTreeSet::new();
    for path in workspace.files() {
        if path.file_name() != Some(OsStr::new(ROOT_MANIFEST)) {
            continue;
        }
        let text = workspace.read(path)?;
        let is_member = path != Path::new(ROOT_MANIFEST);
        violations.extend(manifest_violations(path, &text, is_member));
        local_packages.extend(package_name(&text));
    }
    let approved = workspace.read(Path::new(APPROVED_DEPENDENCIES))?;
    let lock = workspace.read(Path::new(LOCKFILE))?;
    violations.extend(lock_violations(&lock, &local_packages, &approved));
    Ok(violations)
}

/// The lines of a TOML document, each with its line number and table name.
fn entries(text: &str) -> impl Iterator<Item = (usize, &str, &str)> {
    let mut table = "";
    text.lines().enumerate().filter_map(move |(index, line)| {
        let line = line.trim();
        let header = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'));
        if let Some(header) = header {
            table = header.trim_matches(['[', ']']);
        }
        (header.is_none() && !line.is_empty() && !line.starts_with('#')).then_some((
            index + 1,
            table,
            line,
        ))
    })
}

fn manifest_violations(path: &Path, text: &str, is_member: bool) -> Vec<Violation> {
    let violation = |line, message: &str| Violation::new(path, line, CHECK, message.to_owned());
    let mut violations = Vec::new();
    let mut inherits_lints = false;
    for (line, table, entry) in entries(text) {
        let in_lints = table.starts_with("lints") || table.starts_with("workspace.lints");
        if in_lints && (entry.contains("\"allow\"") || entry.contains("\"warn\"")) {
            violations.push(violation(line, "lints may not be relaxed; fix the code"));
        }
        if is_member && table.starts_with("lints.") {
            violations.push(violation(line, "crates may not set their own lint levels"));
        }
        if table.starts_with("patch") || table == "replace" {
            violations.push(violation(
                line,
                "dependencies may not be patched or replaced",
            ));
        }
        inherits_lints |= table == "lints" && entry.replace(' ', "") == "workspace=true";
    }
    if is_member && !inherits_lints {
        violations.push(violation(1, "add `[lints]` with `workspace = true`"));
    }
    violations
}

/// The `name` in the `[package]` table, if the manifest has one.
fn package_name(manifest: &str) -> Option<String> {
    entries(manifest)
        .find_map(|(_, table, entry)| quoted_value(entry, "name").filter(|_| table == "package"))
}

/// The value of a `key = "value"` line.
fn quoted_value(entry: &str, key: &str) -> Option<String> {
    let value = entry
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?
        .trim();
    Some(value.strip_prefix('"')?.strip_suffix('"')?.to_owned())
}

fn lock_violations(
    lock: &str,
    local_packages: &BTreeSet<String>,
    approved: &str,
) -> Vec<Violation> {
    let approved: BTreeSet<&str> = approved
        .lines()
        .map(str::trim)
        .filter(|name| !name.starts_with('#'))
        .collect();
    let mut violations = Vec::new();
    let mut package: Option<(usize, String)> = None;
    let mut external = false;
    let mut finish = |package: Option<(usize, String)>, external: bool| {
        let Some((line, name)) = package else { return };
        let message = if external && !approved.contains(name.as_str()) {
            format!(
                "dependency `{name}` is not approved; the project owner must agree to it first, \
                 then it is listed in {APPROVED_DEPENDENCIES}"
            )
        } else if !external && !local_packages.contains(&name) {
            format!("package `{name}` is not a crate in this repository")
        } else {
            return;
        };
        violations.push(Violation::new(Path::new(LOCKFILE), line, CHECK, message));
    };
    for (line, table, entry) in entries(lock) {
        if table != "package" {
            continue;
        }
        if let Some(name) = quoted_value(entry, "name") {
            finish(package.replace((line, name)), external);
            external = false;
        }
        external |= entry.starts_with("source");
    }
    finish(package, external);
    violations
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::{lock_violations, manifest_violations, package_name};
    use crate::checks::testing::lines;

    fn manifest_lines(text: &str, is_member: bool) -> Vec<usize> {
        lines(&manifest_violations(
            Path::new("Cargo.toml"),
            text,
            is_member,
        ))
    }

    #[test]
    fn a_member_must_inherit_the_workspace_lints() {
        let inheriting = "[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n";
        assert!(
            manifest_lines(inheriting, true).is_empty(),
            "inheriting is all a member needs"
        );
        assert_eq!(manifest_lines("[package]\nname = \"a\"\n", true), [1]);
        assert_eq!(
            manifest_lines(
                "[lints]\nworkspace = true\n[lints.clippy]\nall = \"deny\"\n",
                true
            ),
            [4]
        );
    }

    #[test]
    fn relaxed_lints_and_patches_are_flagged() {
        let root = "[workspace.lints.clippy]\n\
                    all = \"deny\"\n\
                    pedantic = { level = \"allow\", priority = -1 }\n\
                    todo = \"warn\"\n\
                    [patch.crates-io]\n\
                    foo = { path = \"../foo\" }\n\
                    [package.metadata]\n\
                    note = \"allow\"\n";
        assert_eq!(manifest_lines(root, false), [3, 4, 6]);
    }

    #[test]
    fn the_package_name_comes_from_the_package_table() {
        let manifest =
            "[workspace]\nname = \"no\"\n[package]\nname = \"yes\"\n[lib]\nname = \"no\"\n";
        assert_eq!(package_name(manifest).as_deref(), Some("yes"));
    }

    #[test]
    fn the_lockfile_holds_only_local_and_approved_packages() {
        let lock = "version = 4\n\n\
                    [[package]]\nname = \"ours\"\nversion = \"0.1.0\"\n\n\
                    [[package]]\nname = \"vetted\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n\
                    [[package]]\nname = \"sneaky\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n\
                    [[package]]\nname = \"elsewhere\"\nversion = \"0.1.0\"\n";
        let local = BTreeSet::from(["ours".to_owned()]);
        let violations = lock_violations(lock, &local, "# approved\nvetted\n");
        assert_eq!(lines(&violations), [13, 18]);
    }
}
