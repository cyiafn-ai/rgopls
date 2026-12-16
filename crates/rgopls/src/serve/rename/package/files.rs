//! What a renaming of a package does beside its Go files: the
//! `replace` lines of the `go.mod` files that name its directory
//! (gopls's `updateModFiles`), and the files and directories it
//! renames and deletes.

use std::fs;

use gomodfile::{File as ModFile, ModuleAt};

use super::super::super::lookup;
use super::super::super::server::Server;
use super::super::super::view::View;
use super::super::written::Operation;
use super::clauses::Edited;
use crate::oserror::path_error;
use crate::views::in_dir;

/// Whether `path` names a directory, as gopls reads the path of what
/// replaces a module: absolute, or starting with `./` or `../`.
fn local(path: &str) -> bool {
    path.starts_with('/') || path.starts_with("./") || path.starts_with("../")
}

/// Whether moving the directory `old` touches the directory
/// `replaced`: below `old` when the directories below it move too
/// (`moves`), else `old` itself.
fn touched(replaced: &str, old: &str, moves: bool) -> bool {
    if moves {
        format!("{replaced}/").starts_with(&format!("{old}/"))
    } else {
        replaced == old
    }
}

/// The directory that `path`, a directory that replaces a module in
/// the `go.mod` file in `dir`, names.
fn replaced_dir(dir: &str, path: &str) -> String {
    if path.starts_with("./") || path.starts_with("../") {
        gopath::join(dir, path)
    } else {
        path.to_owned()
    }
}

/// The text of the `go.mod` file `text`, at `path`, once each of its
/// `replace` lines that names the directory `old` or one below it
/// names that under `new` instead, or nothing when no line does.
///
/// # Errors
///
/// Go's words for a file that does not parse.
fn moved_replaces(
    path: &str,
    text: &[u8],
    old: &str,
    new: &str,
    moves: bool,
) -> Result<Option<Vec<u8>>, String> {
    let parsed = ModFile::parse(path, text).map_err(|errors| errors.to_string())?;
    let dir = gopath::dir(path);
    let mut affected = Vec::new();
    for replace in &parsed.replaces {
        let to = String::from_utf8_lossy(parsed.syntax.text(replace.new.path)).into_owned();
        if !local(&to) || !touched(&replaced_dir(&dir, &to), old, moves) {
            continue;
        }
        let from = parsed.syntax.text(replace.old.path).to_vec();
        affected.push((from, replaced_dir(&dir, &to)));
    }
    if affected.is_empty() {
        return Ok(None);
    }
    let mut copied = ModFile::parse("", text).map_err(|errors| errors.to_string())?;
    for (from, replaced) in affected {
        let suffix = replaced.strip_prefix(old).unwrap_or(&replaced);
        let target = format!("{new}{suffix}");
        let mut rel = gopath::rel(&dir, &target).unwrap_or(target);
        if !rel.starts_with('/') && !rel.starts_with("../") {
            rel = format!("./{rel}");
        }
        let old_module = ModuleAt {
            path: &from,
            version: b"",
        };
        let new_module = ModuleAt {
            path: rel.as_bytes(),
            version: b"",
        };
        copied.add_replace(old_module, new_module);
    }
    copied.cleanup();
    Ok(Some(gomodfile::format(&copied.syntax)))
}

/// Adds to `edited` the edits of each `go.mod` file of `view` whose
/// `replace` lines name the directory `old`, which moves to `new`.
///
/// # Errors
///
/// Go's words for such a file that cannot be read or parsed.
pub(super) fn mod_files<W>(
    server: &Server<W>,
    view: &View,
    (old, new): (&str, &str),
    moves: bool,
    edited: &mut Edited,
) -> Result<(), String> {
    for uri in view.mod_files() {
        let path = protocol::path_of(uri).unwrap_or_default().into_owned();
        let edits = lookup::with_text(server, uri, |text, _| {
            let after = moved_replaces(&path, text, old, new, moves)?;
            Ok::<_, String>(after.map(|after| godiff::diff(text, &after)))
        })??;
        for edit in edits.into_iter().flatten() {
            edited.add(uri, (edit.start, edit.end), edit.new);
        }
    }
    Ok(())
}

/// The files and directories that moving the package in the directory
/// `old` to `new` renames and deletes: the directory itself when the
/// directories below it move too (`moves`), else each file of it, in
/// the order of their names, and then the directory unless it has a
/// directory in it or `new` is inside it.
///
/// # Errors
///
/// Go's words for a directory that cannot be read.
pub(super) fn operations(old: &str, new: &str, moves: bool) -> Result<Vec<Operation>, String> {
    let uri = protocol::uri_from_path;
    if moves {
        return Ok(vec![Operation::Rename(uri(old), uri(new))]);
    }
    let entries = fs::read_dir(old).map_err(|error| path_error("open", old, &error))?;
    let mut names = Vec::new();
    let mut nested = false;
    for entry in entries {
        let entry = entry.map_err(|error| path_error("readdirent", old, &error))?;
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            nested = true;
        } else {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    let mut done: Vec<Operation> = names
        .iter()
        .map(|name| Operation::Rename(uri(&gopath::join(old, name)), uri(&gopath::join(new, name))))
        .collect();
    if !in_dir(old, new) && !nested {
        done.push(Operation::Delete(uri(old)));
    }
    Ok(done)
}
