//! Comparisons with what Go's `go/build` answered, recorded by
//! `tools/gofixtures`.

use recorded::{compare, compare_file};

mod import;

use super::{Context, Kind, List, Scanned};

/// Go's answers for the seeds of the recorder.
const MATCH_SEEDS: &[u8] = include_bytes!("testdata/match.tsv");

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
    match context.match_file(&name, || Ok(source)) {
        Ok(matches) => matches.to_string(),
        Err(unmatched) => format!("error: {}", unmatched.message("/d", &name)),
    }
}

#[test]
fn matches_agree_with_go_on_the_seeds() {
    assert_eq!(compare(MATCH_SEEDS, match_answer), Ok(745));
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
fn missing() -> Result<Vec<u8>, Box<str>> {
    Err("open /d/x: no such file or directory".into())
}

#[test]
fn a_file_is_opened_only_when_its_name_does_not_decide() {
    let context = context("linux amd64 1 27 - -");
    let matched = |name| {
        context
            .match_file(name, missing)
            .map_err(|unmatched| unmatched.message("/d", name))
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
        Err("open /d/x: no such file or directory".to_owned()),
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
fn only_a_go_file_is_parsed() {
    let scan = |name| Scanned::scan(name, || Ok("package p\n")).unwrap();
    let parsed = |name| scan(name).top.unwrap().go.map(|go| go.package);
    assert_eq!(parsed("a.go"), Some("p".into()));
    assert_eq!(parsed("a.c"), None);
    assert_eq!(parsed("a.s"), None);
}

#[test]
fn a_name_has_the_kind_of_its_last_extension() {
    assert_eq!(Kind::of("x.c.go"), Some(Kind::Go));
    assert_eq!(Kind::of("x.go.syso"), Some(Kind::Syso));
    assert_eq!(Kind::of("x.go.S"), Some(Kind::CgoAssembly));
    assert_eq!(Kind::of("x.S.s"), Some(Kind::Other(List::S)));
    assert_eq!(Kind::of("x.F"), Some(Kind::Other(List::F)));
    assert_eq!(Kind::of("x.f"), Some(Kind::Other(List::F)));
    assert_eq!(Kind::of("x.C"), None);
    assert_eq!(Kind::of("x.go.txt"), None);
    assert_eq!(Kind::of("go"), None);
}
