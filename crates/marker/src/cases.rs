//! Tests of the runner on tests written for it, in `testdata/cases`.
//!
//! Each archive there passes under upstream's runner, and the messages
//! of that run are beside it. `variants.jsonl` lists changes to the
//! archives that leave what the editor asks alone, and `verdicts.jsonl`
//! says how upstream's runner ends on each. The crate's `CLAUDE.md` says
//! how both are recorded.

use std::fs;
use std::path::PathBuf;

use json::Value;

use crate::replay::{Match, replay};
use crate::{Outcome, Test};

/// A file of `testdata/cases`.
pub fn case_file(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/testdata/cases");
    fs::read_to_string(dir.join(name)).unwrap()
}

/// The messages recorded for the archive `base`.
pub fn recording(base: &str) -> String {
    case_file(&base.replace(".txt", ".jsonl"))
}

/// The member `key` of `record`, which is text.
fn text<'a>(record: &'a Value<'_>, key: &str) -> &'a str {
    record.get(key).unwrap().as_str().unwrap()
}

/// The members of the list `key` of `record`.
fn texts<'a>(record: &'a Value<'_>, key: &str) -> Vec<&'a str> {
    let list = record.get(key).unwrap().as_array().unwrap();
    list.iter().map(|item| item.as_str().unwrap()).collect()
}

/// What is compared of a report: all of it, or its first line when
/// upstream goes on with a diff, which this runner does not make.
fn compared(message: &str) -> &str {
    let diffs = [
        "incorrect result locations",
        "does not match @",
        "conflicting updates",
        "completion rankings do not match",
        "returned unexpected results",
        "(-want +got):",
        "foldingRange mismatch:",
        "mismatching PrepareRename result:",
        "unexpected output: got:",
    ];
    if diffs.iter().any(|diff| message.contains(diff)) {
        return message.lines().next().unwrap_or_default();
    }
    let whole = (message, "");
    message.split_once("\n-- diff --\n").unwrap_or(whole).0
}

/// What is compared of each of `messages`, in order: upstream reports
/// some things in the order a Go map gives them.
fn heads<S: AsRef<str>>(messages: &[S]) -> Vec<&str> {
    let compared = messages.iter().map(|message| compared(message.as_ref()));
    let mut heads: Vec<&str> = compared.collect();
    heads.sort_unstable();
    heads
}

/// How the runner ends on the archive `base` with each old text of
/// `edits` changed to the new text after it, in the words of
/// `verdicts.jsonl`, and what is compared of each thing it reports.
fn ending(base: &str, edits: &[&str]) -> String {
    let mut content = case_file(base);
    for pair in edits.chunks(2) {
        let [old, new] = pair else {
            panic!("an odd edit")
        };
        assert_eq!(content.matches(old).count(), 1, "{old}");
        content = content.replace(old, new);
    }
    let test = Test::load(base, content.as_bytes()).unwrap();
    let (outcome, played) = replay(&test, &recording(base), Match::EditedFiles);
    match outcome {
        Outcome::Passed => format!("pass {played:?}"),
        Outcome::Skipped(reason) => format!("skip {:?}", [reason]),
        Outcome::Unsupported(what) => format!("unsupported {what}"),
        Outcome::Failed(reasons) => format!("fail {played:?} {:?}", heads(&reasons)),
    }
}

/// The archives of `testdata/cases`.
const CASES: [&str; 10] = [
    "navigate.txt",
    "inspect.txt",
    "pull.txt",
    "rewrite.txt",
    "fix.txt",
    "command.txt",
    "complete.txt",
    "ranges.txt",
    "walk.txt",
    "outline.txt",
];

#[test]
fn the_cases_pass_and_send_what_upstream_sends() {
    for base in CASES {
        let content = case_file(base);
        let test = Test::load(base, content.as_bytes()).unwrap();
        let ended = replay(&test, &recording(base), Match::Whole);
        assert_eq!(ended, (Outcome::Passed, Ok(())), "{base}");
    }
}

#[test]
fn each_variant_ends_as_it_does_upstream() {
    let (variants, verdicts) = (case_file("variants.jsonl"), case_file("verdicts.jsonl"));
    assert_eq!(variants.lines().count(), verdicts.lines().count());
    let mut wrong = Vec::new();
    for (variant, verdict) in variants.lines().zip(verdicts.lines()) {
        let variant = json::parse(variant.as_bytes()).unwrap();
        let verdict = json::parse(verdict.as_bytes()).unwrap();
        assert_eq!(text(&variant, "name"), text(&verdict, "name"));
        let want = match text(&verdict, "verdict") {
            "fail" => format!("fail Ok(()) {:?}", heads(&texts(&verdict, "messages"))),
            "pass" => "pass Ok(())".to_owned(),
            other => format!("{other} {:?}", texts(&verdict, "messages")),
        };
        let got = ending(text(&variant, "base"), &texts(&variant, "edits"));
        if got != want {
            wrong.push(format!(
                "{}:\n  got  {got}\n  want {want}",
                text(&variant, "name")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The recording of `base` with a message of the server about `boom`
/// behind its answer to `initialize`.
fn told(base: &str, method: &str) -> String {
    let recording = recording(base);
    let mut lines: Vec<&str> = recording.lines().collect();
    let line = format!(
        r#"< {{"jsonrpc":"2.0","method":"{method}","params":{{"type":1,"message":"boom"}}}}"#
    );
    lines.insert(2, &line);
    lines.join("\n")
}

#[test]
fn an_error_in_the_log_of_the_server_fails_a_test_that_does_not_allow_it() {
    let transcript = told("navigate.txt", "window/logMessage");
    let content = case_file("navigate.txt");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    let failed = Outcome::Failed(vec!["the server logged an error: boom".to_owned()]);
    assert_eq!(replay(&test, &transcript, Match::Whole), (failed, Ok(())));
    let allowed = content.replace("-- go.mod --", "-- flags --\n-errors_ok\n-- go.mod --");
    let test = Test::load("navigate.txt", allowed.as_bytes()).unwrap();
    assert_eq!(
        replay(&test, &transcript, Match::Whole),
        (Outcome::Passed, Ok(()))
    );
}

#[test]
fn a_message_the_server_shows_while_it_loads_fails_the_test() {
    let transcript = told("navigate.txt", "window/showMessage");
    let content = case_file("navigate.txt");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    // The replay ends there, so closing the editor fails too.
    let (Outcome::Failed(reasons), _) = replay(&test, &transcript, Match::Whole) else {
        panic!("the test did not fail");
    };
    assert_eq!(
        reasons.first().map(String::as_str),
        Some("the server showed: boom")
    );
}

#[test]
fn a_replay_tells_when_the_editor_sends_something_else() {
    let content = case_file("navigate.txt").replace("\"Use\"", "\"func\"");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    let (outcome, played) = replay(&test, &recording("navigate.txt"), Match::EditedFiles);
    assert_eq!((outcome, played), (Outcome::Passed, Ok(())));
    let (_, played) = replay(&test, &recording("navigate.txt"), Match::Whole);
    assert!(played.unwrap_err().contains("textDocument/didOpen"));
    let content = case_file("navigate.txt").replace("def(\"T\", T)", "def(\"V\", V)");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    let (_, played) = replay(&test, &recording("navigate.txt"), Match::EditedFiles);
    assert!(played.unwrap_err().contains("textDocument/definition"));
    // An answer of the editor to the server that is not upstream's.
    let content = case_file("navigate.txt");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    let answer = |line: &str| line.starts_with("> ") && line.contains(r#""result":[{"#);
    let other = |line: &str| {
        if answer(line) {
            line.replace(
                r#""diagnosticsDelay":"10ms""#,
                r#""diagnosticsDelay":"11ms""#,
            )
        } else {
            line.to_owned()
        }
    };
    let other: Vec<String> = recording("navigate.txt").lines().map(other).collect();
    let other = other.join("\n");
    let (_, played) = replay(&test, &other, Match::Whole);
    let played = played.unwrap_err();
    assert!(played.contains("the editor answered"), "{played}");
}

#[test]
fn a_server_that_hangs_up_ends_the_test_there() {
    let content = case_file("navigate.txt");
    let test = Test::load("navigate.txt", content.as_bytes()).unwrap();
    let recording = recording("navigate.txt");
    let asked = recording
        .find("> {\"jsonrpc\":\"2.0\",\"method\":\"textDocument/implementation\"")
        .unwrap();
    let (start, _) = recording.split_at(asked);
    let (Outcome::Failed(reasons), _) = replay(&test, start, Match::Whole) else {
        panic!("the test did not fail");
    };
    // The marker that asked, and closing the editor. No later marker runs.
    assert_eq!(reasons.len(), 2, "{reasons:?}");
}

/// Notes that make upstream's runner panic, so that no verdict of it can
/// be recorded, and what this runner reports for them: an archive, the
/// text of a note, what takes its place, and the report without the
/// place of the marker.
const PANICS: [[&str; 4]; 4] = [
    [
        "command.txt",
        r#"err="missing answer", answers=`{"addTags":"xml"}`"#,
        r#"err="missing answer", answers=7"#,
        "the answers have to be a string",
    ],
    [
        "fix.txt",
        "end=two, edit=extracted",
        r#"end=two, err="""#,
        "the marker checks nothing",
    ],
    [
        "fix.txt",
        "end=two, edit=extracted",
        r#"end=two, edit="text""#,
        "invalid value for \"edit\": could not convert <nil> (<nil>) to expect.Identifier",
    ],
    [
        "walk.txt",
        r#"preparerename(zero, "")"#,
        r#"preparerename(zero, "x")"#,
        "the server prepares no rename",
    ],
];

#[test]
fn what_upstream_panics_on_is_reported() {
    for [base, old, new, report] in PANICS {
        let ended = ending(base, &[old, new]);
        assert!(ended.starts_with("fail Ok(()) ["), "{ended}");
        // After the place of the marker, to the end of the report.
        let report = format!("{report:?}");
        let report = format!("): {}", report.trim_start_matches('"'));
        assert!(ended.contains(&report), "{ended}");
    }
}
