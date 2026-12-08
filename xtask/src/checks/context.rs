//! Keeps context local and current: every directory that holds sources has a
//! context file, the file names each source and subdirectory beside it, and
//! every path it names still exists.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use super::Violation;
use crate::workspace::Workspace;

/// The name of this check in reports.
const CHECK: &str = "context";
/// The per-directory file that agents read before working in a directory.
const CONTEXT_FILE: &str = "CLAUDE.md";

pub fn scan(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let files = workspace.files();
    let source_dirs: BTreeSet<&Path> = files
        .iter()
        .filter(|path| is_source(path))
        .filter_map(|path| path.parent())
        .collect();
    let mut violations = Vec::new();
    for dir in &source_dirs {
        let context = dir.join(CONTEXT_FILE);
        if files.binary_search(&context).is_err() {
            let message = "this directory holds sources but has no context file; describe its \
                           purpose and each file in it"
                .to_owned();
            violations.push(Violation::new(&context, 1, CHECK, message));
        }
    }
    for context in files
        .iter()
        .filter(|path| path.file_name() == Some(OsStr::new(CONTEXT_FILE)))
    {
        let dir = context.parent().unwrap_or_else(|| Path::new(""));
        let text = workspace.read(context)?;
        let exists = |path: &Path| files.iter().any(|file| file.starts_with(path));
        violations.extend(unmentioned(
            context,
            &text,
            &neighbours(files, &source_dirs, dir),
        ));
        violations.extend(stale(context, &text, |named| {
            exists(&dir.join(named)) || exists(Path::new(named))
        }));
    }
    Ok(violations)
}

fn is_source(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("rs")) || path.file_name() == Some(OsStr::new("Cargo.toml"))
}

/// What the context file of `dir` must name: the Rust files directly in it,
/// and the subdirectories (with a trailing `/`) that lead to more sources.
fn neighbours(files: &[PathBuf], source_dirs: &BTreeSet<&Path>, dir: &Path) -> BTreeSet<String> {
    let first_below = |path: &Path| match path.strip_prefix(dir).ok()?.components().next()? {
        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => {
            None
        }
    };
    let rust_files = files
        .iter()
        .filter(|path| path.parent() == Some(dir) && path.extension() == Some(OsStr::new("rs")))
        .filter_map(|path| first_below(path));
    let subdirectories = source_dirs
        .iter()
        .filter_map(|path| Some(format!("{}/", first_below(path)?)));
    rust_files.chain(subdirectories).collect()
}

/// The inline code spans of a Markdown document with their line numbers,
/// skipping fenced code blocks.
fn code_spans(markdown: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut fenced = false;
    markdown.lines().enumerate().flat_map(move |(index, line)| {
        let fence = line.trim_start().starts_with("```");
        fenced ^= fence;
        let prose = if fenced || fence { "" } else { line };
        prose
            .split('`')
            .skip(1)
            .step_by(2)
            .map(move |span| (index + 1, span))
    })
}

fn unmentioned(context: &Path, text: &str, neighbours: &BTreeSet<String>) -> Vec<Violation> {
    let mentioned: BTreeSet<&str> = code_spans(text).map(|(_, span)| span).collect();
    neighbours
        .iter()
        .filter(|name| !mentioned.contains(name.as_str()))
        .map(|name| {
            let message = format!("`{name}` is not described here; say what it is for");
            Violation::new(context, 1, CHECK, message)
        })
        .collect()
}

fn stale<E: Fn(&str) -> bool>(context: &Path, text: &str, exists: E) -> Vec<Violation> {
    code_spans(text)
        .filter(|(_, span)| is_path_like(span) && !exists(span))
        .map(|(line, span)| {
            let message = format!("`{span}` does not exist; update this file to match the code");
            Violation::new(context, line, CHECK, message)
        })
        .collect()
}

/// Whether a code span reads as a path to a directory or a Rust file.
fn is_path_like(span: &str) -> bool {
    let plain = span
        .chars()
        .all(|part| part.is_ascii_alphanumeric() || "_-./".contains(part));
    let anchored = span
        .starts_with(|first: char| first.is_ascii_alphanumeric() || first == '_' || first == '.');
    plain
        && anchored
        && (span.ends_with('/') || Path::new(span).extension() == Some(OsStr::new("rs")))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::{code_spans, neighbours, stale, unmentioned};
    use crate::checks::testing::lines;

    #[test]
    fn neighbours_are_direct_rust_files_and_source_subdirectories() {
        let files: Vec<PathBuf> = [
            "a/b/deep.rs",
            "a/lib.rs",
            "a/notes.md",
            "a/x/y/z.rs",
            "other/main.rs",
        ]
        .map(PathBuf::from)
        .into();
        let source_dirs = BTreeSet::from([
            Path::new("a"),
            Path::new("a/b"),
            Path::new("a/x/y"),
            Path::new("other"),
        ]);
        let found = neighbours(&files, &source_dirs, Path::new("a"));
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            ["b/", "lib.rs", "x/"]
        );
    }

    #[test]
    fn code_spans_skip_fenced_blocks() {
        let markdown = "Use `one` and `two`.\n```sh\n`three`\n```\nThen `four`.";
        assert_eq!(
            code_spans(markdown).collect::<Vec<_>>(),
            [(1, "one"), (1, "two"), (5, "four")]
        );
    }

    #[test]
    fn every_neighbour_must_be_mentioned() {
        let neighbours = BTreeSet::from(["lexer.rs".to_owned(), "checks/".to_owned()]);
        let context = Path::new("CLAUDE.md");
        assert!(
            unmentioned(context, "`lexer.rs` lexes; `checks/` checks.", &neighbours).is_empty(),
            "both named"
        );
        assert_eq!(
            unmentioned(context, "`lexer.rs` lexes; checks/ checks.", &neighbours).len(),
            1
        );
    }

    #[test]
    fn named_paths_must_exist() {
        let text = "`gone.rs` and `kept.rs`\n`old/` and `cargo xtask check`\n`//` and `Vec<u8>`";
        let violations = stale(Path::new("CLAUDE.md"), text, |named| named == "kept.rs");
        assert_eq!(lines(&violations), [1, 2]);
    }
}
