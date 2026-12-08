//! Tests against upstream's own editor. `testdata/editor.tsv` is what
//! `fake.Editor` of gopls v0.24.0 sends to a server that writes it down,
//! and what it answers when that server asks: see the crate's `CLAUDE.md`.

use std::env;
use std::io;
use std::process::Command;
use std::time::{Duration, Instant};

use json::Value;

use crate::config;
use crate::recorder::Session;
use crate::{Config, Editor, EditorError, Entry, Notice, Sandbox};

/// What the server of the Go program asks the editor, in order: a method
/// and its parameters. `$WORK` is the URI of the working directory.
const ASKS: [[&str; 2]; 20] = [
    [
        "workspace/configuration",
        r#"{"items":[{"section":"gopls"},{"section":"other"},{"scopeUri":"$WORK","section":"gopls"},{}]}"#,
    ],
    ["workspace/configuration", r#"{"items":[]}"#],
    [
        "workspace/configuration",
        r#"{"items":[{"scopeUri":"","section":"gopls"}]}"#,
    ],
    [
        "client/registerCapability",
        r#"{"registrations":[{"id":"1","method":"workspace/didChangeWatchedFiles","registerOptions":{"watchers":[{"globPattern":"**/*.go"}]}}]}"#,
    ],
    [
        "client/unregisterCapability",
        r#"{"unregisterations":[{"id":"1","method":"workspace/didChangeWatchedFiles"}]}"#,
    ],
    ["window/workDoneProgress/create", r#"{"token":"t1"}"#],
    [
        "window/showDocument",
        r#"{"uri":"$WORK/a.go","takeFocus":true}"#,
    ],
    [
        "window/showMessageRequest",
        r#"{"type":1,"message":"choose","actions":[{"title":"yes"}]}"#,
    ],
    ["workspace/workspaceFolders", "null"],
    ["workspace/applyEdit", r#"{"edit":{"documentChanges":[]}}"#],
    ["workspace/applyEdit", r#"{"edit":{"changes":{}}}"#],
    [
        "workspace/applyEdit",
        r#"{"edit":{"changes":{"$WORK/a.go":[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"newText":"x"}]}}}"#,
    ],
    ["workspace/codeLens/refresh", "null"],
    ["workspace/inlayHint/refresh", "null"],
    ["workspace/diagnostic/refresh", "null"],
    ["workspace/foldingRange/refresh", "null"],
    ["workspace/inlineValue/refresh", "null"],
    ["workspace/semanticTokens/refresh", "null"],
    [
        "workspace/textDocumentContent/refresh",
        r#"{"uri":"$WORK/a.go"}"#,
    ],
    ["rgopls/unknown", "{}"],
];

/// What the server writes down when an editor opens every file of the
/// archive `content`, the first one twice, and the server asks its
/// questions if the comment of the archive says so.
fn answer(content: &[u8]) -> String {
    let asking = content.starts_with(b"ask");
    let script = if asking { &ASKS[..] } else { &[] };
    let mut session = Session::start(content, script, Duration::from_secs(30));
    let editor = &mut session.editor;
    assert_eq!(
        json::to_string(editor.server_capabilities()),
        r#"{"hoverProvider":true}"#,
        "what the server can do"
    );
    let archive = txtar::parse(content);
    let opened = archive
        .files
        .iter()
        .filter(|file| !matches!(&*file.name, "settings.json" | "capabilities.json" | "env"));
    let opened: Vec<&str> = opened.map(|file| &*file.name).collect();
    for name in opened.iter().chain(opened.first()) {
        editor.open_file(name).unwrap();
    }
    assert_eq!(editor.opened(), opened.len(), "open files");
    if asking {
        let asked = editor.call("rgopls/ask", &Value::Null);
        assert_eq!(asked.unwrap(), Value::Null, "the server has asked");
        assert_eq!(editor.state().shown_documents().len(), 1, "shown");
    }
    session.end()
}

#[test]
fn editors_send_what_upstream_sends() {
    let recorded = include_bytes!("testdata/editor.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(16), "records");
}

/// What a server tells the editor in the tests of the state. `$WORK` is
/// the URI of the working directory.
const TOLD: [[&str; 2]; 17] = [
    ["tell window/logMessage", r#"{"type":1,"message":"bad"}"#],
    ["tell window/showMessage", r#"{"type":3,"message":"hello"}"#],
    [
        "tell textDocument/publishDiagnostics",
        r#"{"uri":"$WORK/a.go","diagnostics":[{"message":"first"}]}"#,
    ],
    [
        "tell textDocument/publishDiagnostics",
        r#"{"uri":"$WORK/b.go","diagnostics":[]}"#,
    ],
    [
        "tell textDocument/publishDiagnostics",
        r#"{"uri":"$WORK/a.go","diagnostics":[]}"#,
    ],
    [
        "tell $/progress",
        r#"{"token":"t1","value":{"kind":"begin","title":"load"}}"#,
    ],
    [
        "tell $/progress",
        r#"{"token":2,"value":{"kind":"begin","title":"load"}}"#,
    ],
    [
        "tell $/progress",
        r#"{"token":3,"value":{"kind":"begin","title":"scan"}}"#,
    ],
    ["tell $/progress", r#"{"token":2,"value":{"kind":"end"}}"#],
    [
        "tell $/progress",
        r#"{"token":"t1","value":{"kind":"report","message":"half"}}"#,
    ],
    [
        "tell $/progress",
        r#"{"token":"t1","value":{"kind":"end"}}"#,
    ],
    // Work that never began, and a token that is a string, not a number.
    [
        "tell $/progress",
        r#"{"token":"t3","value":{"kind":"end"}}"#,
    ],
    ["tell $/progress", r#"{"token":"2","value":{"kind":"end"}}"#],
    // A token that is used again ends the work it began last.
    [
        "tell $/progress",
        r#"{"token":"t1","value":{"kind":"begin","title":"check"}}"#,
    ],
    [
        "tell $/progress",
        r#"{"token":"t1","value":{"kind":"end"}}"#,
    ],
    [
        "workspace/applyEdit",
        r#"{"edit":{"documentChanges":[{"kind":"create","uri":"$WORK/new.go"},{"textDocument":{"uri":"$WORK/a.go","version":1},"edits":[]}]}}"#,
    ],
    [
        "workspace/applyEdit",
        r#"{"edit":{"changes":{"$WORK/a.go":[]},"documentChanges":[{"kind":"delete","uri":"$WORK/a.go"}]}}"#,
    ],
];

const ONE_FILE: &[u8] = b"-- a.go --\npackage a\n";

#[test]
fn the_state_holds_what_the_server_told() {
    let mut session = Session::start(ONE_FILE, &TOLD, Duration::from_secs(30));
    let editor = &mut session.editor;
    assert_eq!(editor.buffer("a.go"), None, "not open yet");
    editor.open_file("a.go").unwrap();
    assert_eq!(editor.buffer("a.go"), Some(&b"package a\n"[..]), "open");
    editor.call("rgopls/ask", &Value::Null).unwrap();
    let state = editor.state();
    let counts = |title| [state.started(title), state.completed(title)];
    assert_eq!(counts("load"), [2, 2], "load");
    assert_eq!(counts("scan"), [1, 0], "scan");
    assert_eq!(counts("check"), [1, 1], "check");
    assert_eq!(counts(""), [0, 0], "work that never began");
    let notice = |level, message: &str| Notice {
        level,
        message: message.to_owned(),
    };
    assert_eq!(state.logs(), [notice(1, "bad")], "logs");
    assert_eq!(state.shown_messages(), [notice(3, "hello")], "shown");
    let published: Vec<String> = state
        .published()
        .map(|(uri, params)| format!("{uri} {}", json::to_string(params)))
        .collect();
    let work = editor.uri("");
    let wanted = [
        format!(r#"{work}/b.go {{"uri":"{work}/b.go","diagnostics":[]}}"#),
        format!(r#"{work}/a.go {{"uri":"{work}/a.go","diagnostics":[]}}"#),
    ];
    assert_eq!(published, wanted, "the last diagnostics of each file");
    session.end();
}

#[test]
fn the_changes_a_server_asks_for_are_kept() {
    let mut session = Session::start(ONE_FILE, &TOLD, Duration::from_secs(30));
    let editor = &mut session.editor;
    editor.call("rgopls/ask", &Value::Null).unwrap();
    let work = editor.uri("");
    let edits: Vec<String> = editor.take_edits().iter().map(json::to_string).collect();
    let wanted = [
        format!(r#"{{"kind":"create","uri":"{work}/new.go"}}"#),
        format!(r#"{{"textDocument":{{"uri":"{work}/a.go","version":1}},"edits":[]}}"#),
    ];
    assert_eq!(edits, wanted, "the changes of the edit that was accepted");
    assert_eq!(editor.take_edits(), [], "taken");
    let lines = session.end();
    let answers: Vec<&str> = lines
        .lines()
        .filter(|line| line.starts_with("answer"))
        .collect();
    let wanted = [
        r#"answer {"applied":true,"failedChange":0}"#,
        r#"answer {"applied":false,"failedChange":0,"failureReason":"Edit.Changes is unsupported"}"#,
    ];
    assert_eq!(answers, wanted, "answers");
}

#[test]
fn an_editor_waits_for_what_the_server_tells() {
    let mut session = Session::start(ONE_FILE, &TOLD, Duration::from_millis(300));
    let editor = &mut session.editor;
    editor.notify("rgopls/ask", &Value::Null).unwrap();
    assert_eq!(
        editor.state().completed("check"),
        0,
        "nothing is taken in yet"
    );
    let waited = editor.wait_until("check to end", |state| state.completed("check") == 1);
    assert!(waited.is_ok(), "{waited:?}");
    assert_eq!(editor.state().started("load"), 2, "what came before");
    let before = Instant::now();
    let waited = editor.wait_until("the moon", |state| state.completed("moon") == 1);
    assert!(before.elapsed() < Duration::from_secs(10), "it gives up");
    let Err(EditorError::Timeout(what)) = waited else {
        panic!("{waited:?}");
    };
    assert_eq!(&*what, "the moon", "what the editor waited for");
    let failed = editor.call("rgopls/fail", &Value::Null);
    let Err(EditorError::Call { code: 7, message }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(&*message, "no", "the message of the error");
    let hung = editor.call("rgopls/quit", &Value::Null);
    assert!(matches!(hung, Err(EditorError::Read(_))), "{hung:?}");
    // The server is gone for good.
    let hung = editor.wait_until("more", |_| false);
    assert!(matches!(hung, Err(EditorError::Read(_))), "{hung:?}");
    assert_eq!(session.server.join().unwrap().len(), 6, "lines");
    session.sandbox.remove().unwrap();
}

/// Two questions of a server, each asked once the one before is
/// answered.
const ASKED: [[&str; 2]; 2] = [
    [
        "workspace/applyEdit",
        r#"{"edit":{"documentChanges":[{"kind":"create","uri":"$WORK/one.go"}]}}"#,
    ],
    [
        "workspace/applyEdit",
        r#"{"edit":{"documentChanges":[{"kind":"create","uri":"$WORK/two.go"}]}}"#,
    ],
];

#[test]
fn an_editor_takes_in_what_has_come_without_waiting() {
    let mut session = Session::start(ONE_FILE, &ASKED, Duration::from_secs(30));
    let editor = &mut session.editor;
    let before = Instant::now();
    editor.attend().unwrap();
    assert!(before.elapsed() < Duration::from_secs(10), "nothing came");
    editor.notify("rgopls/ask", &Value::Null).unwrap();
    let mut edits = Vec::new();
    while edits.len() < 2 {
        assert!(before.elapsed() < Duration::from_secs(20), "{edits:?}");
        editor.attend().unwrap();
        edits.extend(editor.take_edits());
    }
    let hung = editor.call("rgopls/quit", &Value::Null);
    assert!(matches!(hung, Err(EditorError::Read(_))), "{hung:?}");
    // The thread that reads from the server ends a moment later.
    let hung = loop {
        let attended = editor.attend();
        if attended.is_err() {
            break attended;
        }
        assert!(before.elapsed() < Duration::from_secs(20), "never gone");
    };
    assert!(matches!(hung, Err(EditorError::Read(_))), "{hung:?}");
    let lines = session.server.join().unwrap();
    let answers = lines.iter().filter(|line| line.starts_with("answer"));
    assert_eq!(answers.count(), 2, "{lines:?}");
    session.sandbox.remove().unwrap();
}

#[test]
fn an_unsound_configuration_is_refused() {
    let sandbox = Sandbox::new(&recorded::scratch("fake").unwrap(), &[], &[]).unwrap();
    let connect = |settings: &str, capabilities: Option<&[u8]>| {
        let settings = json::parse(settings.as_bytes()).unwrap();
        let config = Config {
            settings: &settings,
            capabilities,
            env: &[],
            timeout: Duration::from_secs(30),
        };
        Editor::connect(&sandbox, &config, io::empty(), io::sink()).map(|_| ())
    };
    let refused = connect(r#"{"env":{}}"#, None);
    assert!(
        matches!(refused, Err(EditorError::EnvInSettings)),
        "{refused:?}"
    );
    let refused = connect("{}", Some(b"{"));
    assert!(matches!(refused, Err(EditorError::Json(_))), "{refused:?}");
    // A sound one fails later: nobody answers.
    let refused = connect("null", Some(b"{}"));
    assert!(matches!(refused, Err(EditorError::Read(_))), "{refused:?}");
    sandbox.remove().unwrap();
}

#[test]
fn an_editor_asks_for_edits_unless_its_capabilities_say_otherwise() {
    let resolves = |overlay: &str| {
        let capabilities = config::capabilities(Some(overlay.as_bytes())).unwrap();
        config::resolves_edits(&capabilities)
    };
    assert!(config::resolves_edits(&config::capabilities(None).unwrap()));
    assert!(resolves("{}"));
    let support = |support: &str| {
        resolves(&format!(
            r#"{{"textDocument":{{"codeAction":{{"resolveSupport":{support}}}}}}}"#
        ))
    };
    // Go fills the struct it has, so an empty object changes nothing.
    assert!(support("{}"));
    assert!(!support("null"));
    assert!(!support(r#"{"properties":[]}"#));
    assert!(!support(r#"{"properties":["command"]}"#));
    assert!(support(r#"{"properties":["command","edit"]}"#));
    assert!(!support(r#"{"properties":"edit"}"#));
}

/// The files of the test against a real server: a package with one
/// mistake.
const MISTAKE: &[u8] = b"-- go.mod --\nmodule example.com/a\n\ngo 1.21\n\
-- a.go --\npackage a\n\nvar x int = \"s\"\n";

/// Drives the server that `RGOPLS_SERVER` names, with any arguments after
/// it: gopls, or rgopls once it serves. Without the variable there is
/// nothing to drive and the test passes.
#[test]
fn a_real_server_serves_the_editor() {
    let Ok(server) = env::var("RGOPLS_SERVER") else {
        return;
    };
    let mut words = server.split_whitespace();
    let mut command = Command::new(words.next().unwrap());
    command.args(words);
    let archive = txtar::parse(MISTAKE);
    let mut files = Vec::new();
    for file in &archive.files {
        files.push(Entry {
            name: &file.name,
            data: &file.data,
        });
    }
    let sandbox = Sandbox::new(&recorded::scratch("fake").unwrap(), &files, &[]).unwrap();
    let settings = json::parse(br#"{"diagnosticsDelay":"10ms"}"#).unwrap();
    let config = Config {
        settings: &settings,
        capabilities: None,
        env: &[],
        timeout: Duration::from_secs(60),
    };
    let mut editor = Editor::launch(&sandbox, &config, &mut command).unwrap();
    for (count, title) in [
        (0, "diagnosing initial workspace load"),
        (1, "diagnosing opened files"),
    ] {
        for name in archive.files.iter().take(count).map(|file| &*file.name) {
            editor.open_file(name).unwrap();
        }
        let done = editor.wait_until(title, |state| state.completed(title) == 1);
        assert!(done.is_ok(), "{done:?}");
    }
    let uri = editor.uri("a.go");
    let published = editor.state().published().find(|(file, _)| *file == uri);
    let diagnostics = published.and_then(|(_, params)| params.get("diagnostics"));
    let diagnostics = diagnostics.map_or_default(json::to_string);
    assert!(diagnostics.contains("cannot use"), "{diagnostics}");
    let position =
        format!(r#"{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":2,"character":4}}}}"#);
    let position = json::parse(position.as_bytes()).unwrap();
    let hover = editor.call("textDocument/hover", &position).unwrap();
    let hover = json::to_string(&hover);
    assert!(hover.contains("var x int"), "{hover}");
    let errors = editor.state().logs().iter().filter(|log| log.level == 1);
    assert_eq!(errors.count(), 0, "error logs");
    editor.close().unwrap();
    sandbox.remove().unwrap();
}

#[test]
fn a_server_that_does_not_serve_is_reported() {
    let sandbox = Sandbox::new(&recorded::scratch("fake").unwrap(), &[], &[]).unwrap();
    let config = Config {
        settings: &Value::Null,
        capabilities: None,
        env: &[],
        timeout: Duration::from_millis(300),
    };
    let launch = |command: &mut Command| Editor::launch(&sandbox, &config, command).map(|_| ());
    let missing = launch(&mut Command::new(sandbox.root().join("no-server")));
    assert!(matches!(missing, Err(EditorError::Start(_))), "{missing:?}");
    // A server that says nothing. It is killed when the editor gives up.
    let before = Instant::now();
    let silent = launch(Command::new("sleep").arg("20"));
    assert!(matches!(silent, Err(EditorError::Timeout(_))), "{silent:?}");
    assert!(before.elapsed() < Duration::from_secs(10), "it gives up");
    sandbox.remove().unwrap();
}
