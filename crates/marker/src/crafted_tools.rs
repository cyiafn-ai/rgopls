//! Tests of the runner on what the MCP tools of gopls do not answer, and
//! on a server that asks the editor something while a tool runs. They
//! change the recording of `tools.txt` as the tests of `crafted` change
//! the others.

use std::time::{Duration, Instant};

use crate::cases::{case_file, recording};
use crate::crafted::reports;
use crate::replay::{Match, replay};
use crate::{Outcome, Test};

/// The recording of `tools.txt` in four pieces: up to the message that
/// the MCP tools answer the call `id` with, that message, what follows
/// it, and the end, from where the editor shuts the server down. A test
/// that fails before the editor calls anything ends as the last piece
/// does.
fn pieces(recording: &str, id: &str) -> [String; 4] {
    let head = format!(r#"mcp< {{"jsonrpc":"2.0","id":{id},"#);
    let answer = |line: &&str| line.starts_with(&head);
    let answer = recording.lines().find(answer).unwrap();
    let (before, after) = recording.split_once(answer).unwrap();
    let closes = after.find("> {\"jsonrpc\":\"2.0\",\"method\":\"shutdown\"");
    let (after, closing) = after.split_at(closes.unwrap());
    [before, answer, after, closing].map(str::to_owned)
}

/// How the runner ends on `tools.txt` against `transcript`, and what
/// the replay finds wrong with what the runner sent.
fn played(transcript: &str) -> (Outcome, Result<(), String>) {
    let content = case_file("tools.txt");
    let test = Test::load("tools.txt", content.as_bytes()).unwrap();
    replay(&test, transcript, Match::Whole)
}

/// What the runner reports on `tools.txt` when the MCP tools answer
/// the call `id` with `answer`: a result, or an error after `!`. An
/// answer to how the client says hello, the calls 1 and 2, ends the
/// test.
fn answered(id: &str, answer: &str) -> String {
    let member = answer.strip_prefix('!').map_or_else(
        || format!(r#""result":{answer}"#),
        |error| format!(r#""error":{error}"#),
    );
    let message = format!(r#"mcp< {{"jsonrpc":"2.0","id":{id},{member}}}"#);
    let [before, _, after, closing] = pieces(&recording("tools.txt"), id);
    let after = if matches!(id, "1" | "2") {
        "\n"
    } else {
        &after
    };
    reports(played(&[&before, &*message, after, &closing].concat()).0)
}

/// The start of the report of the first tool call of `tools.txt` when
/// the tool does not answer what the test expects, up to what it
/// answered.
const WORKSPACE: &str = "unexpected mcp tools call go_workspace return: diff:\ngot:\n";

/// Answers that the tools of gopls do not give: the id of the call, the
/// answer, and the start of what the runner then reports. The calls 1
/// and 2 are how the client says hello, and 3 is the first of a tool.
const ANSWERS: [[&str; 3]; 11] = [
    // Text is joined, and what is no text is reported where it is.
    [
        "3",
        r#"{"content":[{"type":"text","text":"a"},{"type":"image","data":"","mimeType":"image/png"},{"type":"text","text":"b"},{"type":"audio","data":"","mimeType":"audio/wav"}]}"#,
        "unsupported return content[1] type: *mcp.ImageContent | unsupported return content[3] type: *mcp.AudioContent | WORKSPACEab\n\nwant:\nThe `$WORKDIR` directory",
    ],
    // A line end is added to text that has none, and to no other.
    [
        "3",
        r#"{"content":[{"type":"text","text":"a\n"}]}"#,
        "WORKSPACEa\n\nwant:\n",
    ],
    ["3", r#"{"content":[]}"#, "WORKSPACE\n\nwant:\n"],
    ["3", "{}", "WORKSPACE\n\nwant:\n"],
    // The working directory is `$WORKDIR` wherever it is in the text.
    [
        "3",
        r#"{"content":[{"type":"text","text":"$ROOT/work/a and $ROOT/work"}]}"#,
        "WORKSPACE$WORKDIR/a and $WORKDIR\n\nwant:\n",
    ],
    [
        "3",
        r#"!{"code":-32602,"message":"unknown tool \"go_workspace\""}"#,
        "failed to call mcp tool: calling \"tools/call\": unknown tool \"go_workspace\"\n",
    ],
    [
        "3",
        r#"{"content":[{"type":"blob"}]}"#,
        "failed to call mcp tool: calling \"tools/call\": unrecognized content type \"blob\"\n",
    ],
    // The last call of the test, with an answer that passes.
    [
        "8",
        r#"{"content":[{"type":"text","text":"failed to "},{"type":"text","text":"resolve name \"Nope\"\n"}]}"#,
        "Passed",
    ],
    // A client that cannot say hello ends the test there.
    [
        "2",
        r#"!{"code":-32603,"message":"no"}"#,
        "fail to connect to mcp server: calling \"initialize\": no\n",
    ],
    [
        "2",
        r#"{"protocolVersion":"1999-01-01"}"#,
        "fail to connect to mcp server: unsupported protocol version: \"1999-01-01\"\n",
    ],
    [
        "1",
        r#"{"supportedVersions":["2026-07-28"]}"#,
        "fail to connect to mcp server: the server speaks the protocol of 2026-07-28, which this client does not\n",
    ],
];

#[test]
fn answers_the_tools_of_gopls_do_not_give_are_judged_as_upstream_judges_them() {
    let mut wrong = Vec::new();
    for [id, answer, want] in ANSWERS {
        let (got, want) = (answered(id, answer), want.replace("WORKSPACE", WORKSPACE));
        if !got.starts_with(&want) {
            wrong.push(format!("{answer}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The editor answers what the server asks while a tool runs. Upstream's
/// editor does that on a thread of its own, and a tool may wait for the
/// answer: here the tool answers only once the editor has. The editor
/// looks for what the server sends every few milliseconds.
#[test]
fn the_editor_answers_the_server_while_a_tool_runs() {
    let started = Instant::now();
    let asks = r#"< {"jsonrpc":"2.0","id":"ask","method":"window/workDoneProgress/create","params":{"token":"t"}}"#;
    let answer = r#"> {"jsonrpc":"2.0","id":"ask","result":null}"#;
    let [before, tool, after, closing] = pieces(&recording("tools.txt"), "3");
    let asked = [asks, answer, r#"answered "ask""#, &tool].join("\n");
    let ended = played(&[before, asked, after, closing].concat());
    assert_eq!(ended, (Outcome::Passed, Ok(())));
    assert!(started.elapsed() < Duration::from_secs(10), "it waited");
}

/// Upstream connects to the tools once the server has loaded the
/// workspace and shown no message. A server that shows one ends the
/// test before the client says hello.
#[test]
fn a_message_the_server_shows_while_it_loads_keeps_the_client_away() {
    let shows =
        r#"< {"jsonrpc":"2.0","method":"window/showMessage","params":{"type":1,"message":"boom"}}"#;
    let [before, _, _, closing] = pieces(&recording("tools.txt"), "1");
    let mut lines: Vec<&str> = before.lines().collect();
    // Before the client asks what the server can do.
    lines.pop();
    lines.insert(2, shows);
    lines.extend(closing.lines());
    let failed = Outcome::Failed(vec!["the server showed: boom".to_owned()]);
    assert_eq!(played(&lines.join("\n")), (failed, Ok(())));
}
