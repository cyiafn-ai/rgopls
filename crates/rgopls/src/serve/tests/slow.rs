//! Tests of what only time shows: an editor that is slow to make a
//! token, and a folder that goes while its view is diagnosed.

use std::path::Path;
use std::time::Duration;
use std::{fs, thread};

use super::sessions::{Session, done, framed, request};
use super::views::{LOADED, answering, open, started, until, viewed};

/// The call that asks an editor to make a token.
const CREATE: &str = "window/workDoneProgress/create";

/// Starts a server whose `go` command lists no packages for an editor
/// that shows progress, with the settings `wishes`, opens a file, and
/// returns the session when the server has asked for the token to
/// show the error of the load under: its second call.
fn asked_for_a_token(root: &Path, folder: &str, wishes: &str) -> Session {
    let reports = r#"{"window":{"workDoneProgress":true}}"#;
    let session = started(root, folder, wishes, reports);
    until(&session, CREATE);
    session.step(done(1), 0);
    until(&session, LOADED);
    session.step(framed(&open(folder)), 0);
    until(&session, CREATE);
    session
}

/// gopls tells the user of the error of a load before it says what
/// the error means for the open files, however long the editor takes
/// to make the token. A session that ends meanwhile waits for the
/// token too, and a diagnosis that was given up meanwhile still
/// leaves the error told.
#[test]
fn an_editor_that_is_slow_to_make_a_token_is_waited_for() {
    const BEGUN: &str = r#""kind":"begin","title":"Error loading workspace""#;
    const NOW: &str = r#""diagnosticsDelay":"0s""#;
    const ON_SAVE: &str = r#""diagnosticsDelay":"0s","diagnosticsTrigger":"Save""#;
    let (root, path) = answering();
    let shutdown = request(Some(5), "shutdown");
    let changed = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":"#,
            r#"{{"uri":"file://{}/a.go","version":2}},"contentChanges":[{{"text":"package b\n"}}]}}}}"#,
        ),
        path
    );
    let cancel = concat!(
        r#"{"jsonrpc":"2.0","id":5,"method":"window/workDoneProgress/cancel","#,
        r#""params":{"token":"none"}}"#,
    );
    // The settings, what the editor sends before it makes the token
    // and after, and what the start of the work comes before.
    let cases = [
        (NOW, "", "", r#""source":"go list""#),
        (NOW, &*shutdown, "", "Shutdown session"),
        (ON_SAVE, &*changed, cancel, r#""id":5"#),
    ];
    for (wishes, before, after, follows) in cases {
        let mut session = asked_for_a_token(&root, &path, wishes);
        // Time for a server that does not wait to go on.
        for step in [before, "", after] {
            if step.is_empty() {
                thread::sleep(Duration::from_millis(50));
                session.step(done(2), 0);
            } else {
                session.step(framed(step), 0);
            }
        }
        let got = until(&session, follows);
        let at = |mark: &str| got.iter().position(|body| body.contains(mark));
        let (begun, followed) = (at(BEGUN), at(follows));
        assert!(begun.is_some() && begun < followed, "{before} {got:?}");
        assert_eq!(session.end(true).code, 0);
    }
    fs::remove_dir_all(root).unwrap();
}

/// A request that finds the token made before the diagnosis looks
/// leaves the error to the diagnosis that asked: the work begins with
/// it, and has no news of the same error.
#[test]
fn an_error_is_told_once_whoever_sees_the_token_first() {
    let (root, path) = answering();
    let mut session = asked_for_a_token(&root, &path, r#""diagnosticsDelay":"0s""#);
    // By now the diagnosis looks for the token eight times a second.
    thread::sleep(Duration::from_millis(300));
    let cancel = concat!(
        r#"{"jsonrpc":"2.0","id":5,"method":"window/workDoneProgress/cancel","#,
        r#""params":{"token":"none"}}"#,
    );
    let mut both = done(2);
    both.extend(framed(cancel));
    session.step(both, 0);
    let got = until(&session, r#""source":"go list""#);
    let count = |mark: &str| got.iter().filter(|body| body.contains(mark)).count();
    let counts = [r#""kind":"begin""#, r#""kind":"report""#].map(count);
    assert_eq!(counts, [1, 0], "{got:?}");
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}

/// gopls diagnoses a view to the end when its folder goes meanwhile:
/// the user is told of the error of its load after the delay, and
/// the view says nothing of the files any more.
#[test]
fn a_view_whose_folder_goes_is_diagnosed_to_the_end() {
    let (root, path) = answering();
    let (mut session, _) = viewed(&root, &path, r#""diagnosticsDelay":"150ms""#);
    let goes = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","id":5,"method":"workspace/didChangeWorkspaceFolders","params":"#,
            r#"{{"event":{{"added":[],"removed":[{{"uri":"file://{}","name":"f"}}]}}}}}}"#,
        ),
        path
    );
    let mut both = framed(&open(&path));
    both.extend(framed(&goes));
    session.step(both, 0);
    let got = until(&session, "No active builds contain");
    let at = |mark: &str| got.iter().position(|body| body.contains(mark));
    let (gone, told) = (at(r#""id":5"#), at("errors loading workspace: "));
    assert!(gone.is_some() && gone < told, "{got:?}");
    assert!(
        got.iter()
            .all(|body| !body.contains("initialization failed")),
        "{got:?}"
    );
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}
