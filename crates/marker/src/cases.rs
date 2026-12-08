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
fn case_file(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/testdata/cases");
    fs::read_to_string(dir.join(name)).unwrap()
}

/// The messages recorded for the archive `base`.
fn recording(base: &str) -> String {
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
    ];
    if diffs.iter().any(|diff| message.contains(diff)) {
        return message.lines().next().unwrap_or_default();
    }
    message
}

/// What is compared of each of `messages`, in order: upstream reports
/// some things in the order a Go map gives them.
fn heads<S: AsRef<str>>(messages: &[S]) -> Vec<&str> {
    let compared = messages.iter().map(|message| compared(message.as_ref()));
    let mut heads: Vec<&str> = compared.collect();
    heads.sort_unstable();
    heads
}

/// How the runner ends on the variant `record` of an archive, in the
/// words of `verdicts.jsonl`, and what is compared of each thing it reports.
fn ending(record: &Value<'_>) -> String {
    let base = text(record, "base");
    let mut content = case_file(base);
    for pair in texts(record, "edits").chunks(2) {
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

#[test]
fn the_cases_pass_and_send_what_upstream_sends() {
    for base in ["navigate.txt", "inspect.txt", "pull.txt", "rewrite.txt"] {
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
        let got = ending(&variant);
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

/// Document changes that gopls does not answer a rename with, and the
/// first line of what the marker that asked reports. `U` stands for the
/// address of the working directory, `R0` for the range of nothing at the
/// start of a file, `R1` for its first byte and `EMPTY` for the path of
/// an empty directory. `!` ends a rename that failed.
const CHANGES: [[&str; 2]; 18] = [
    [
        r#"[{"kind":"create","uri":"U/a.go"}]"#,
        "rename failed: CreateFile file://$ROOT/work/a.go: file exists!",
    ],
    [
        r#"[{"kind":"create","uri":"U/n.go"},{"kind":"create","uri":"U/n.go"}]"#,
        "rename failed: CreateFile file://$ROOT/work/n.go: file exists!",
    ],
    [
        r#"[{"kind":"create","uri":"U/n.go"},{"textDocument":{"uri":"U/n.go"},"edits":[{"range":R0,"newText":"package x\n"}]}]"#,
        "rename: unexpected change to file n.go; got diff:",
    ],
    [
        r#"[{"kind":"delete","uri":"U/a.go"},{"textDocument":{"uri":"U/a.go"},"edits":[]}]"#,
        "rename failed: read: file file://$ROOT/work/a.go was deleted!",
    ],
    [
        r#"[{"kind":"delete","uri":"U/a.go"},{"kind":"create","uri":"U/a.go"}]"#,
        "rename: got:",
    ],
    [
        r#"[{"textDocument":{"uri":"U/nowhere.go"},"edits":[]}]"#,
        "rename failed: no mapper for \"nowhere.go\"!",
    ],
    [
        r#"[{"textDocument":{"uri":"U/b.go"},"edits":[{"range":R1,"newText":"x"},{"range":R1,"newText":"y"}]}]"#,
        "rename failed: diff has overlapping edits!",
    ],
    [
        r#"[{"kind":"rename","oldUri":"U/one","newUri":"U/three"}]"#,
        "rename: unexpected change to file one/one.go; got diff:",
    ],
    [
        r#"[{"kind":"rename","oldUri":"U/nowhere.go","newUri":"U/x.go"}]"#,
        "rename failed: stat $ROOT/work/nowhere.go: no such file or directory!",
    ],
    [
        r#"[{"kind":"rename","oldUri":"U/b.go","newUri":"U/z.go"},{"textDocument":{"uri":"U/z.go"},"edits":[{"range":R1,"newText":"P"}]}]"#,
        "rename: unexpected change to file b.go; got diff:",
    ],
    [
        r#"[{"kind":"delete","uri":"U/one"}]"#,
        "rename: missing change to file a.go; want:",
    ],
    [
        r#"[{"kind":"delete","uri":"U/one","options":{"recursive":true}}]"#,
        "rename: unexpected change to file $CRATE/one/one.go; got diff:",
    ],
    [
        r#"[{"kind":"delete","uri":"file://EMPTY"}]"#,
        "rename failed: DeleteFile file://EMPTY: file does not exist!",
    ],
    [
        r#"[{"kind":"delete","uri":"U/nowhere"}]"#,
        "lstat $ROOT/work/nowhere: no such file or directory",
    ],
    [
        r#"[{"kind":"copy"}]"#,
        "rename failed: unmarshaling result: DocumentChanges: unexpected kind: \"copy\"!",
    ],
    [
        "[{}]",
        "rename failed: unmarshaling result: DocumentChanges: unexpected kind: %!q(<nil>)!",
    ],
    ["null", "rename: missing change to file a.go; want:"],
    ["[]", "rename: missing change to file a.go; want:"],
];

#[test]
fn changes_gopls_does_not_make_are_judged_as_upstream_judges_them() {
    let content = case_file("rewrite.txt");
    let test = Test::load("rewrite.txt", content.as_bytes()).unwrap();
    let recording = recording("rewrite.txt");
    let answer = recording
        .lines()
        .find(|line| line.starts_with("< ") && line.contains(r#""newText":"final""#))
        .unwrap();
    let id = answer.rsplit(',').next().unwrap();
    let empty = recorded::scratch("marker-empty").unwrap();
    let empty = empty.to_string_lossy();
    let mut wrong = Vec::new();
    for [changes, want] in CHANGES {
        let range = |end: u8| {
            format!(
                r#"{{"start":{{"line":0,"character":0}},"end":{{"line":0,"character":{end}}}}}"#
            )
        };
        let changes = changes
            .replace("U/", "file://$ROOT/work/")
            .replace("R0", &range(0))
            .replace("R1", &range(1))
            .replace("EMPTY", &empty);
        let other = format!(r#"< {{"jsonrpc":"2.0","result":{{"documentChanges":{changes}}},{id}"#);
        let (outcome, _) = replay(&test, &recording.replace(answer, &other), Match::Whole);
        let Outcome::Failed(reasons) = outcome else {
            panic!("the test did not fail");
        };
        // Without the place of the marker, and without the advice that
        // ends a failed rename.
        let got = reasons.first().and_then(|reason| reason.lines().next());
        let got = got
            .unwrap_or_default()
            .replace(env!("CARGO_MANIFEST_DIR"), "$CRATE")
            .replace(&*empty, "EMPTY")
            .replace("a.go:16:49 (rewrite.txt:28:49): ", "")
            .replace(". (Use @renameerr for expected errors.)", "!");
        if got != want {
            wrong.push(format!("{changes}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    fs::remove_dir_all(&*empty).unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
