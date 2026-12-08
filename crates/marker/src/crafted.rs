//! Tests of the runner on answers that gopls does not give: an answer of
//! a recording of `testdata/cases` is changed for one that a server
//! would have to send to reach a report. What the runner then reports is
//! upstream's by reading its code, not by running it.

use std::fs;

use crate::cases::{case_file, recording};
use crate::replay::{Match, replay};
use crate::{Outcome, Test};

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

/// How the runner ends on the archive `base`, and what the replay finds
/// wrong with what the editor sent, when `change` makes other lines of
/// the answer of the server to the first call that holds `asked`. It
/// gets that answer and the end of it, which is the id of the call.
fn tampered<F>(base: &str, asked: &str, change: F) -> (Outcome, Result<(), String>)
where
    F: FnOnce(&str, &str) -> String,
{
    tampered_in(&[base, &case_file(base)], Match::Whole, asked, change)
}

/// As [`tampered`], on `content` in place of the text of the archive.
/// `matching` says whether the content is that of the recording.
fn tampered_in<F>(
    [base, content]: &[&str; 2],
    matching: Match,
    asked: &str,
    change: F,
) -> (Outcome, Result<(), String>)
where
    F: FnOnce(&str, &str) -> String,
{
    let test = Test::load(base, content.as_bytes()).unwrap();
    let recording = recording(base);
    let call = |line: &&str| line.starts_with("> ") && line.contains(asked);
    let id = recording.lines().find(call).unwrap();
    let id = format!(",{}", id.rsplit(',').next().unwrap());
    let answer =
        |line: &&str| line.starts_with("< {\"jsonrpc\":\"2.0\",\"result\"") && line.ends_with(&id);
    let answer = recording.lines().find(answer).unwrap();
    let other = change(answer, &id);
    replay(&test, &recording.replace(answer, &other), matching)
}

/// How the runner ends on the archive `base` when the server answers
/// the first call that holds `asked` with `result`.
pub fn swapped(base: &str, asked: &str, result: &str) -> Outcome {
    let answer = |_: &str, id: &str| format!(r#"< {{"jsonrpc":"2.0","result":{result}{id}"#);
    tampered(base, asked, answer).0
}

/// As [`swapped`], on the archive with the text `old` changed to `new`.
pub fn swapped_edited(base: &str, [old, new]: [&str; 2], asked: &str, result: &str) -> Outcome {
    let content = case_file(base);
    assert_eq!(content.matches(old).count(), 1, "{old}");
    let answer = |_: &str, id: &str| format!(r#"< {{"jsonrpc":"2.0","result":{result}{id}"#);
    let edited = content.replace(old, new);
    tampered_in(&[base, &edited], Match::EditedFiles, asked, answer).0
}

/// Everything that `outcome` reports, each without the place of its
/// marker and with a line end after the last.
pub fn reports(outcome: Outcome) -> String {
    let Outcome::Failed(reasons) = outcome else {
        return format!("{outcome:?}");
    };
    let report = |reason: &String| {
        let whole = ("", reason.as_str());
        reason.split_once("): ").unwrap_or(whole).1.to_owned()
    };
    let reports: Vec<String> = reasons.iter().map(report).collect();
    format!("{}\n", reports.join(" | "))
}

/// How the runner ends on the archive `base` when the server refuses
/// the first call that holds `asked`, with `message`.
fn refused(base: &str, asked: &str, message: &str) -> Outcome {
    let error = |_: &str, id: &str| {
        format!(r#"< {{"jsonrpc":"2.0","error":{{"code":-32603,"message":"{message}"}}{id}"#)
    };
    tampered(base, asked, error).0
}

/// What is wrong with how the runner ends on the archive `base` for
/// each of `answers`: a call, the answer to it, and the start of what
/// the runner then reports. An answer after `!` is the message of an
/// error. `fill` writes out what an answer has a short name for.
pub fn misjudged<F>(base: &str, answers: &[[&str; 3]], fill: F) -> Vec<String>
where
    F: Fn(&str) -> String,
{
    let mut wrong = Vec::new();
    for [asked, answer, want] in answers {
        let outcome = answer.strip_prefix('!').map_or_else(
            || swapped(base, asked, &fill(answer)),
            |message| refused(base, asked, message),
        );
        let got = reports(outcome);
        if !got.starts_with(want) {
            wrong.push(format!("{answer}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    wrong
}

/// A range on one line as the protocol writes it.
pub fn range_json([line, start, end]: [u8; 3]) -> String {
    format!(
        r#"{{"start":{{"line":{line},"character":{start}}},"end":{{"line":{line},"character":{end}}}}}"#
    )
}

/// The first line of each of the first `count` things that `outcome`
/// reports, without the place of the marker.
fn first_lines(outcome: Outcome, count: usize) -> String {
    let Outcome::Failed(reasons) = outcome else {
        return format!("{outcome:?}");
    };
    let line = |reason: &String| {
        let line = reason.lines().next().unwrap_or_default();
        let whole = ("", line);
        line.split_once("): ").unwrap_or(whole).1.to_owned()
    };
    let lines: Vec<String> = reasons.iter().take(count).map(line).collect();
    lines.join(" | ")
}

#[test]
fn changes_gopls_does_not_make_are_judged_as_upstream_judges_them() {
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
        let result = format!(r#"{{"documentChanges":{changes}}}"#);
        let outcome = swapped("rewrite.txt", r#""newName":"final""#, &result);
        // Without the advice that ends a failed rename.
        let got = first_lines(outcome, 1)
            .replace(env!("CARGO_MANIFEST_DIR"), "$CRATE")
            .replace(&*empty, "EMPTY")
            .replace(". (Use @renameerr for expected errors.)", "!");
        if got != want {
            wrong.push(format!("{changes}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    fs::remove_dir_all(&*empty).unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The call in `fix.txt` for the code actions at a place that has none
/// of the kind its marker wants, which wants an error.
const NO_ACTION: &str = r#""range":{"start":{"line":15,"character":14}"#;

/// The call in `fix.txt` for the edit of a code action, which its marker
/// checks against diffs.
const EDIT: &str = r#""end":{"line":15,"character":15}}},"ResolveEdits""#;

/// The first call in `command.txt` for what a command needs, the answers
/// to which the server refuses.
const NEEDS: &str = r#""param":{"command":"gopls.modify_tags","arguments":[{"Modification":"add","URI":"file://$ROOT/work/a.go","Range":{"start":{"line":15"#;

/// Answers that gopls does not give when it is asked about code actions:
/// the archive, the call, the answer, and the first line of each thing
/// the runner then reports, as upstream's code words them.
const ACTIONS: [[&str; 4]; 13] = [
    [
        "fix.txt",
        NO_ACTION,
        r#"[{"title":"A","kind":"refactor.inline.call"},{"title":"B\"","kind":"refactor.inline.call"},{"title":"C","kind":"quickfix"}]"#,
        r#"got "found 2 CodeActions of kind refactor.inline.call for this diagnostic, want 1\n\tfound \"A\" (refactor.inline.call)\n\tfound \"B\\\"\" (refactor.inline.call)\n\tfound \"C\" (quickfix)", does not match pattern `found 0 CodeActions`"#,
    ],
    ["fix.txt", NO_ACTION, "null", "Passed"],
    [
        "fix.txt",
        NO_ACTION,
        r#"[{"title":"A","kind":"refactor.inline.call","edit":{"documentChanges":[]}}]"#,
        "@codeaction succeeded unexpectedly, want content matching `found 0 CodeActions`",
    ],
    [
        "fix.txt",
        NO_ACTION,
        r#"[{"title":"A","kind":"refactor.inline.call","edit":{}}]"#,
        "@codeaction succeeded unexpectedly, want content matching `found 0 CodeActions`",
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T\"","kind":"k"}"#,
        r#"codeAction failed: bad action: the server returned a CodeAction "T\"" with no Edit and no Command"#,
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T","kind":"k","edit":null,"command":null}"#,
        r#"codeAction failed: bad action: the server returned a CodeAction "T" with no Edit and no Command"#,
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T","kind":"k","edit":{"changes":{"U/a.go":[]},"documentChanges":[]}}"#,
        r#"internal error: discarding unexpected CodeAction{Kind=k, Title="T"}.Edit.Changes | codeaction: missing change to file a.go; want:"#,
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T","kind":"k","edit":{"changes":{},"documentChanges":[]},"command":{"title":"c","command":"x"}}"#,
        r#"internal error: discarding unexpected CodeAction{Kind=k, Title="T"}.Command | codeaction: missing change to file a.go; want:"#,
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T","kind":"k","edit":{"documentChanges":null}}"#,
        "codeaction: missing change to file a.go; want:",
    ],
    [
        "fix.txt",
        EDIT,
        r#"{"title":"T","kind":"k","edit":{"documentChanges":[{"kind":"create","uri":"U/a.go"}]}}"#,
        "changedFiles failed: CreateFile file://$ROOT/work/a.go: file exists",
    ],
    [
        "command.txt",
        NEEDS,
        r#"["x"]"#,
        r#"got "failed to unmarshal resolved command: json: cannot unmarshal array into Go value of type protocol.ExecuteCommandParams", want substring "has unexpected type float64""#,
    ],
    [
        "command.txt",
        NEEDS,
        "null",
        r#"got "the server resolved the command to null", want substring "has unexpected type float64""#,
    ],
    [
        "command.txt",
        NEEDS,
        r#"{"command":"gopls.modify_tags","formFields":[{"id":"q\"","error":"no"}]}"#,
        r#"got "form field \"q\\\"\" error: no", want substring "has unexpected type float64""#,
    ],
];

#[test]
fn code_actions_gopls_does_not_offer_are_judged_as_upstream_judges_them() {
    let mut wrong = Vec::new();
    for [base, asked, result, want] in ACTIONS {
        let result = result.replace("U/", "file://$ROOT/work/");
        let outcome = swapped(base, asked, &result);
        let got = first_lines(outcome, want.split(" | ").count());
        if got != want {
            wrong.push(format!("{result}\n  got  {got}\n  want {want}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_command_goes_to_the_server_as_go_writes_it() {
    // The edit has no changes, so the command runs: one that the
    // recording does not have, with a list of arguments that is empty.
    let action = r#"{"title":"T","kind":"k","edit":{"documentChanges":null},"command":{"title":"c","command":"x","arguments":[]}}"#;
    let answer = |_: &str, id: &str| format!(r#"< {{"jsonrpc":"2.0","result":{action}{id}"#);
    let (_, played) = tampered("fix.txt", EDIT, answer);
    let played = played.unwrap_err();
    let sent = r#""params":{"arguments":[{"method":"command/resolve","param":{"command":"x"}}],"command":"gopls.lsp"}}"#;
    assert!(played.contains(sent), "{played}");
}

#[test]
fn changes_a_server_asks_for_outside_a_command_are_not_its_changes() {
    // The server asks for a change to `b.go` before it answers what
    // actions there are. The command of the action then changes `a.go`.
    let stray = r#"{"jsonrpc":"2.0","method":"workspace/applyEdit","params":{"edit":{"documentChanges":[{"textDocument":{"version":1,"uri":"file://$ROOT/work/b.go"},"edits":[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"newText":"x"}]}]}},"id":99}"#;
    let applied = r#"{"jsonrpc":"2.0","result":{"applied":true,"failedChange":0},"id":99}"#;
    let before = |answer: &str, _: &str| format!("< {stray}\n> {applied}\n{answer}");
    let asked = r#""range":{"start":{"line":5,"character":8},"end":{"line":5,"character":17}}"#;
    let ended = tampered("command.txt", asked, before);
    assert_eq!(ended, (Outcome::Passed, Ok(())));
}
