//! Tests of what only time shows: an editor that is slow to make a
//! token, and a folder that goes while its view is diagnosed.

use std::path::Path;
use std::time::Duration;
use std::{fs, thread};

use super::sessions::{Session, done, framed, request};
use super::views::{LOADED, answering, comes, goes, open, started, until, viewed};

/// The call that asks an editor to make a token.
const CREATE: &str = "window/workDoneProgress/create";

/// A request that changes nothing, with the id 5.
const CANCEL: &str = concat!(
    r#"{"jsonrpc":"2.0","id":5,"method":"window/workDoneProgress/cancel","#,
    r#""params":{"token":"none"}}"#,
);

/// How the work that shows the error of a load begins.
const BEGUN: &str = r#""kind":"begin","title":"Error loading workspace""#;

/// The settings that leave a change without a diagnosis until the
/// file is saved.
const ON_SAVE: &str = r#""diagnosticsDelay":"0s","diagnosticsTrigger":"Save""#;

/// The setting that has a change diagnosed at once.
const NOW: &str = r#""diagnosticsDelay":"0s""#;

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

/// The answer to request 5, which cancels a work or takes a folder
/// away in these sessions.
const FIFTH: &str = r#""id":5"#;

/// The editor changes the text of the file it opened in `folder` to
/// `text`, written as in a JSON string.
fn changed(folder: &str, text: &str) -> String {
    format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":"#,
            r#"{{"uri":"file://{}/a.go","version":2}},"contentChanges":[{{"text":"{}"}}]}}}}"#,
        ),
        folder, text
    )
}

/// A text for the open file that is in another package.
const RENAMED: &str = r"package b\n";

/// gopls tells the user of the error of a load before it says what
/// the error means for the open files, however long the editor takes
/// to make the token. A session that ends meanwhile waits for the
/// token too, and a diagnosis that was given up meanwhile still
/// leaves the error told.
#[test]
fn an_editor_that_is_slow_to_make_a_token_is_waited_for() {
    let (root, path) = answering();
    let shutdown = request(Some(5), "shutdown");
    let changed = changed(&path, RENAMED);
    // The settings, what the editor sends before it makes the token
    // and after, and what the start of the work comes before.
    let cases = [
        (NOW, "", "", r#""source":"go list""#),
        (NOW, &*shutdown, "", "Shutdown session"),
        (ON_SAVE, &*changed, CANCEL, FIFTH),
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
/// it, and has no news of the same error. The diagnosis after a
/// change that came before the token finds the work begun by the one
/// before it, and its error is news.
#[test]
fn an_error_is_told_once_by_the_diagnosis_that_asked() {
    let (root, path) = answering();
    let changed = changed(&path, RENAMED);
    // What the editor sends before the token and with it, and how
    // often the work then begins and has news.
    let cases = [("", CANCEL, [1, 0]), (&*changed, "", [1, 1])];
    for (before, with, want) in cases {
        let mut session = asked_for_a_token(&root, &path, NOW);
        let mut token = done(2);
        if !before.is_empty() {
            session.step(framed(before), 0);
        }
        if !with.is_empty() {
            token.extend(framed(with));
        }
        // By now the token is looked for eight times a second.
        thread::sleep(Duration::from_millis(300));
        session.step(token, 0);
        let got = until(&session, r#""source":"go list""#);
        let count = |mark: &str| got.iter().filter(|body| body.contains(mark)).count();
        let counts = [r#""kind":"begin""#, r#""kind":"report""#].map(count);
        assert_eq!(counts, want, "{before} {got:?}");
        assert_eq!(session.end(true).code, 0);
    }
    fs::remove_dir_all(root).unwrap();
}

/// gopls begins the work when the editor makes the token, whatever
/// became of the diagnosis that asked for it: here a change gave it
/// up, and nothing is diagnosed after a change before the file is
/// saved.
#[test]
fn the_work_begins_when_the_token_is_made_whoever_waits() {
    let (root, path) = answering();
    let mut session = asked_for_a_token(&root, &path, ON_SAVE);
    session.step(framed(&changed(&path, RENAMED)), 0);
    thread::sleep(Duration::from_millis(50));
    session.step(done(2), 0);
    until(&session, BEGUN);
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
    let got = while_going(&session, &open(&path), &path);
    let (gone, told) = (
        place(&got, FIFTH),
        place(&got, "errors loading workspace: "),
    );
    assert!(gone.is_some() && gone < told, "{got:?}");
    assert!(
        got.iter()
            .all(|body| !body.contains("initialization failed")),
        "{got:?}"
    );
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}

/// A view whose folder goes while it waits to be diagnosed after a
/// change says once more what it has to say of the files, and then
/// nothing any more: what it said before goes with it.
#[test]
fn a_view_that_goes_says_its_last_of_the_files() {
    let (root, path) = answering();
    fs::write(root.join("go.mod"), "module example.com/v\n").unwrap();
    let (mut session, _) = viewed(&root, &path, r#""diagnosticsDelay":"150ms""#);
    session.step(framed(&open(&path)), 0);
    until(&session, "initialization failed");
    let got = while_going(&session, &changed(&path, RENAMED), &path);
    let gone = place(&got, FIFTH);
    let (once, cleared) = (
        place(&got, "initialization failed"),
        place(&got, r#"go.mod","diagnostics":[]"#),
    );
    assert!(gone.is_some() && gone < once && gone < cleared, "{got:?}");
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}

/// Sends `first` and the removal of `folder` in one write, so that the
/// folder goes while its view still has to be diagnosed, and returns
/// what the server says up to the view's last word of the files.
fn while_going(session: &Session, first: &str, folder: &str) -> Vec<String> {
    let mut both = framed(first);
    both.extend(framed(&goes(folder)));
    session.step(both, 0);
    until(session, "No active builds contain")
}

/// Where among `got` the first message with `mark` is.
fn place(got: &[String], mark: &str) -> Option<usize> {
    got.iter().position(|body| body.contains(mark))
}

/// Starts a server for an editor that shows progress and a `go`
/// command that tells nothing, opens a file in `folder`, which gets
/// no view, lets the command answer and brings the folder. It returns
/// the session when the server has asked for the token to show the
/// error of the new view under, and the id of that call.
fn asked_by_a_new_view(root: &Path, folder: &str) -> (Session, i64) {
    let reports = r#"{"window":{"workDoneProgress":true}}"#;
    fs::write(root.join("nogo"), "").unwrap();
    let session = started(root, &format!("{folder}/sub"), NOW, reports);
    until(&session, CREATE);
    session.step(done(1), 0);
    session.step(framed(&open(folder)), 0);
    until(&session, CREATE);
    session.step(done(2), 0);
    session.step(framed(CANCEL), 0);
    until(&session, FIFTH);
    fs::remove_file(root.join("nogo")).unwrap();
    session.step(framed(&comes(folder)), 0);
    until(&session, CREATE);
    session.step(done(3), 0);
    until(&session, CREATE);
    (session, 4)
}

/// The first diagnosis of a view that is made while a file is open
/// waits for the token of its error, and gopls gives it up when the
/// session ends, the folder goes or the file changes meanwhile. The
/// work begins all the same when the editor makes the token, and only
/// a diagnosis that was not given up says what it found of the files,
/// also when a request finds the token made. A file that changes to
/// another package is diagnosed anew: that diagnosis has news of the
/// error and says what it finds.
#[test]
fn the_first_diagnosis_of_a_view_is_given_up_when_things_change() {
    const SAID: &str = r#"go.mod","diagnostics":[{"#;
    let (root, path) = answering();
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("go.mod"), "module example.com/v\n").unwrap();
    // What the editor sends before it makes the token and with it,
    // and how often the work then has news and something is said of
    // the module file.
    let cases = [
        (String::new(), "", [0, 1]),
        (String::new(), CANCEL, [0, 1]),
        (request(Some(8), "shutdown"), "", [0, 0]),
        (goes(&path), "", [0, 0]),
        (changed(&path, r"package a\n// more\n"), "", [0, 0]),
        (changed(&path, RENAMED), "", [1, 1]),
    ];
    for (before, with, [news, said]) in cases {
        let (mut session, token) = asked_by_a_new_view(&root, &path);
        let mut answer = done(token);
        if !before.is_empty() {
            session.step(framed(&before), 0);
        }
        if !with.is_empty() {
            answer.extend(framed(with));
        }
        // By now the token is looked for eight times a second.
        thread::sleep(Duration::from_millis(300));
        session.step(answer, 0);
        // The work begins without another word of the editor.
        let mut got = until(&session, BEGUN);
        thread::sleep(Duration::from_millis(300));
        session.step(framed(&request(Some(7), "$sync")), 0);
        got.extend(until(&session, r#""id":7"#));
        let count = |mark: &str| got.iter().filter(|body| body.contains(mark)).count();
        let counts = [BEGUN, r#""kind":"report""#, SAID].map(count);
        assert_eq!(counts, [1, news, said], "{before} {got:?}");
        assert_eq!(session.end(true).code, 0);
    }
    fs::remove_dir_all(root).unwrap();
}
