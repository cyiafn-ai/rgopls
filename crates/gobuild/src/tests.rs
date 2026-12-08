//! Comparisons with what Go's `go/build` and `go/build/constraint`
//! answered, recorded by `tools/gofixtures`.

use std::io;

use recorded::{compare, compare_file};

use super::constraint::{self, Invalid};
use super::{Context, Kind, Unmatched};

/// Go's answers for the seeds of the recorder.
const CONSTRAINT_SEEDS: &[u8] = include_bytes!("testdata/constraint.tsv");
const MATCH_SEEDS: &[u8] = include_bytes!("testdata/match.tsv");

/// What the crate makes of a line, in the form of the recorder: whether
/// it is a constraint of either kind, the expression or the error, and
/// for an expression two evaluations, its `// +build` lines and its Go
/// version.
fn constraint_answer(line: &[u8]) -> String {
    let (go_build, plus_build) = (
        constraint::is_go_build(line),
        constraint::is_plus_build(line),
    );
    let mut lines = vec![format!("gobuild={go_build} plusbuild={plus_build}")];
    match constraint::parse(line) {
        Err(invalid @ Invalid::Syntax { offset, .. }) => {
            lines.push(format!("error: {invalid} @{offset}"));
        }
        Err(invalid) => lines.push(format!("error: {invalid}")),
        Ok(x) => {
            let first =
                x.eval(&mut |tag| matches!(tag, "linux" | "amd64" | "cgo" | "a" | "go1.18"));
            let second = x.eval(&mut |tag| tag.len().is_multiple_of(2));
            lines.push(format!("parse: {x}"));
            lines.push(format!("eval: {first} {second}"));
            lines.push(match constraint::plus_build_lines(&x) {
                Ok(plus) => format!("plus: {}", plus.join("|")),
                Err(invalid) => format!("pluserror: {invalid}"),
            });
            lines.push(format!(
                "version: {}",
                constraint::go_version(&x).unwrap_or_default()
            ));
        }
    }
    lines.join("\n")
}

/// The tags of a context line, where `-` stands for none.
fn tags(list: &str) -> Vec<Box<str>> {
    list.split(',')
        .filter(|&tag| tag != "-")
        .map(Box::from)
        .collect()
}

/// The build that the first line of a match record describes.
fn context(line: &str) -> Context {
    let words: Vec<&str> = line.split(' ').collect();
    Context {
        goos: words[0].into(),
        goarch: words[1].into(),
        compiler: "gc".into(),
        cgo_enabled: words[2] == "1",
        release: words[3].parse().unwrap(),
        build_tags: tags(words[4]),
        tool_tags: tags(words[5]),
    }
}

/// Whether the file of a match record is part of its build, or the error
/// as Go words it for a file in the directory `/d`.
fn match_answer(input: &[u8]) -> String {
    let mut parts = input.splitn(3, |&byte| byte == b'\n');
    let context = context(str::from_utf8(parts.next().unwrap()).unwrap());
    let name = gounicode::lossy(parts.next().unwrap());
    let source = parts.next().unwrap();
    match context.match_file(&name, || Ok(source.to_vec())) {
        Ok(matches) => matches.to_string(),
        Err(Unmatched::Read(fault)) => format!("error: read /d/{name}: {fault}"),
        Err(unmatched) => format!("error: {name}: {unmatched}"),
    }
}

#[test]
fn constraints_agree_with_go_on_the_seeds() {
    assert_eq!(compare(CONSTRAINT_SEEDS, constraint_answer), Ok(94));
}

#[test]
fn matches_agree_with_go_on_the_seeds() {
    assert_eq!(compare(MATCH_SEEDS, match_answer), Ok(733));
}

#[test]
fn constraints_agree_with_go_on_recorded_fixtures() {
    let compared = compare_file("GOBUILD_CONSTRAINT", constraint_answer);
    assert!(
        matches!(compared, Ok(None | Some(100_000..))),
        "{compared:?}"
    );
}

#[test]
fn matches_agree_with_go_on_recorded_fixtures() {
    let compared = compare_file("GOBUILD_MATCH", match_answer);
    assert!(
        matches!(compared, Ok(None | Some(100_000..))),
        "{compared:?}"
    );
}

/// A file that cannot be opened.
fn missing() -> io::Result<Vec<u8>> {
    Err(io::Error::from(io::ErrorKind::NotFound))
}

#[test]
fn a_file_is_opened_only_when_its_name_does_not_decide() {
    let context = context("linux amd64 1 27 - -");
    let matched = |name| {
        context
            .match_file(name, missing)
            .map_err(|unmatched| unmatched.to_string())
    };
    assert_eq!(
        matched("x_windows.go"),
        Ok(false),
        "a file for another system"
    );
    assert_eq!(matched("x.txt"), Ok(false), "a file that is no source");
    assert_eq!(matched("_x.go"), Ok(false), "a file that is set aside");
    assert_eq!(matched("x_linux.syso"), Ok(true), "an object file");
    assert_eq!(
        matched("x_linux.go"),
        Err("entity not found".to_owned()),
        "a file to read"
    );
}

#[test]
fn a_release_tag_is_a_plain_number_up_to_the_release() {
    let context = context("linux amd64 1 27 - -");
    let held: Vec<&str> = [
        "go1.1", "go1.27", "go1.28", "go1.0", "go1.+5", "go1.05", "go1.", "go1", "go2.1",
    ]
    .into_iter()
    .filter(|tag| context.match_tag(tag))
    .collect();
    assert_eq!(held, ["go1.1", "go1.27"]);
}

#[test]
fn a_name_has_the_kind_of_its_last_extension() {
    assert_eq!(Kind::of("x.c.go"), Some(Kind::Go));
    assert_eq!(Kind::of("x.go.syso"), Some(Kind::Syso));
    assert_eq!(Kind::of("x.go.S"), Some(Kind::Other));
    assert_eq!(Kind::of("x.go.txt"), None);
    assert_eq!(Kind::of("go"), None);
}
