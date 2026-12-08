//! Tests against upstream's own loader. `testdata/vendored.tsv` and
//! `testdata/cases.tsv` are what `loadMarkerTest` of gopls v0.24.0 makes of
//! the vendored tests and of small archives, sound and not: see the
//! crate's `CLAUDE.md` for how they are written.

use std::env;
use std::fs;
use std::path::Path;
use std::process;

use gosyntax::literal::{quote, unquote_bytes};

use crate::{Kind, List, Switch, Test, Text, names};

/// How many files of one kind a test has, and how many bytes they hold.
fn size(test: &Test<'_>, kind: Kind) -> String {
    let bytes: usize = test.files(kind).map(|file| file.data.len()).sum();
    format!("{}/{bytes}", test.files(kind).count())
}

/// The golden files of a test as upstream keeps them: how many ids, how
/// many paths under them, and how many bytes.
fn golden(test: &Test<'_>) -> String {
    let mut ids: Vec<&str> = Vec::new();
    let mut entries: Vec<&str> = Vec::new();
    let mut bytes = 0;
    for file in test.files(Kind::Golden) {
        let name = file.name.strip_prefix('@').unwrap_or_default();
        let (id, path) = name.split_once('/').unwrap_or((name, ""));
        ids.push(id);
        // `@id` and `@id/` are one entry, and the later file is its content.
        let entry = name
            .strip_suffix('/')
            .filter(|_| path.is_empty())
            .unwrap_or(name);
        if !entries.contains(&entry) {
            entries.push(entry);
            bytes += test.golden(id, path).map_or(0, <[u8]>::len);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    format!("{}/{}/{bytes}", ids.len(), entries.len())
}

const TEXTS: [(&str, Text); 4] = [
    ("min_go", Text::MinGo),
    ("max_go", Text::MaxGo),
    ("min_go_command", Text::MinGoCommand),
    ("max_go_command", Text::MaxGoCommand),
];

const LISTS: [(&str, List); 3] = [
    ("write_sumfile", List::WriteSumfile),
    ("skip_goos", List::SkipGoos),
    ("skip_goarch", List::SkipGoarch),
];

const SWITCHES: [(&str, Switch); 6] = [
    ("cgo", Switch::Cgo),
    ("ignore_extra_diags", Switch::IgnoreExtraDiags),
    ("filter_builtins", Switch::FilterBuiltins),
    ("filter_keywords", Switch::FilterKeywords),
    ("errors_ok", Switch::ErrorsOk),
    ("mcp", Switch::Mcp),
];

/// The settings of a test that are not at their defaults, in the notation
/// of the Go program.
fn settings(test: &Test<'_>) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(reason) = &test.skip {
        parts.push(format!("skip={}", quote(reason)));
    }
    for (name, flag) in TEXTS {
        let value = test.flags.text(flag);
        if !value.is_empty() {
            parts.push(format!("{name}={}", quote(value)));
        }
    }
    for (name, flag) in LISTS {
        let items: Vec<String> = test.flags.list(flag).map(quote).collect();
        if !items.is_empty() {
            parts.push(format!("{name}=[{}]", items.join(" ")));
        }
    }
    for (name, flag) in SWITCHES {
        let by_default = matches!(name, "filter_builtins" | "filter_keywords");
        let on = test.flags.is_on(flag);
        if on != by_default {
            parts.push(format!("{name}={on}"));
        }
    }
    parts
}

/// A test in the notation of the Go program: the sizes of its parts, then
/// each setting that is not at its default.
fn summary(test: &Test<'_>) -> String {
    let mut parts = vec![format!(
        "files={} proxy={} golden={} notes={}",
        size(test, Kind::Source),
        size(test, Kind::Proxy),
        golden(test),
        test.notes.len()
    )];
    parts.extend(settings(test));
    let mut env: Vec<String> = test
        .env
        .iter()
        .map(|variable| format!("{}={}", variable.name, variable.value))
        .collect();
    env.sort();
    if !env.is_empty() {
        parts.push(format!("env={}", quote(&env.join(","))));
    }
    if let Some(settings) = test.settings.as_object() {
        let mut keys: Vec<&str> = settings.iter().map(|(key, _)| key).collect();
        keys.sort_unstable();
        // A key written twice is one setting: the later value counts.
        keys.dedup();
        parts.push(format!("settings={}", quote(&keys.join(","))));
    }
    if let Some(capabilities) = test.capabilities() {
        parts.push(format!("capabilities={}", capabilities.len()));
    }
    parts.join(" ")
}

/// The answer for an archive in the notation of the Go program.
fn answer(name: &str, content: &[u8]) -> String {
    Test::load(name, content).map_or_else(|_| "E".to_owned(), |test| summary(&test))
}

#[test]
fn vendored_tests_load_as_upstream_loads_them() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/gopls/marker/testdata");
    let names = names(&dir).unwrap();
    let mut wanted: Vec<&str> = Vec::new();
    for line in include_str!("testdata/vendored.tsv").lines() {
        let (name, want) = line.split_once('\t').unwrap();
        let content = fs::read(dir.join(name)).unwrap();
        assert_eq!(answer(name, &content), want, "{name}");
        wanted.push(name);
    }
    wanted.sort_unstable();
    assert_eq!(names, wanted, "the tests under {}", dir.display());
    assert_eq!(names.len(), 408, "tests");
}

#[test]
fn only_txt_files_are_tests() {
    let dir = env::temp_dir().join(format!("rgopls-marker-names-{}", process::id()));
    fs::create_dir_all(dir.join("sub")).unwrap();
    for name in ["b.txt", "sub/a.txt", "sub/c.go", "notes.md", "sub/txt"] {
        fs::write(dir.join(name), "").unwrap();
    }
    let found = names(&dir);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found.unwrap(), ["b.txt", "sub/a.txt"], "names");
}

#[test]
fn small_archives_load_as_upstream_loads_them() {
    let mut count = 0;
    for line in include_str!("testdata/cases.tsv").lines() {
        let (content, want) = line.split_once('\t').unwrap();
        let content = unquote_bytes(content.as_bytes()).unwrap();
        assert_eq!(answer("case", &content), want, "{line}");
        count += 1;
    }
    assert_eq!(count, 75, "cases");
}
