//! Tests of settings that change in a session with views, where no
//! recording can be compared: gopls loads two views at once, and
//! says nothing where the server says what it has not built.

use std::path::Path;
use std::time::Duration;
use std::{fs, thread};

use super::sessions::{Session, done, framed, request};
use super::views::{LOADED, answering, comes, open, started, until};

/// The call that asks an editor for settings.
const ASKS: &str = "workspace/configuration";

/// The editor says that its settings changed, a call with the id 6.
const CHANGED: &str = concat!(
    r#"{"jsonrpc":"2.0","id":6,"method":"workspace/didChangeConfiguration","#,
    r#""params":{"settings":null}}"#,
);

/// Starts a server with the `go` command of `root` for the folder
/// `folder` and an editor that answers questions about settings, and
/// returns it when the folder has its view.
fn asking(root: &Path, folder: &str) -> Session {
    let session = started(root, folder, "", r#"{"workspace":{"configuration":true}}"#);
    until(&session, ASKS);
    session.step(done(1), 0);
    until(&session, LOADED);
    session
}

/// Build flags of its own, which make the settings of a folder other
/// than before.
const FLAGS: &str = r#""buildFlags":["-x"]"#;

/// The editor's answer to the call `id` of the server: settings with
/// the members `members`.
fn saying(id: i64, members: &str) -> Vec<u8> {
    framed(&format!(
        r#"{{"jsonrpc":"2.0","id":{id},"result":[{{{members}}}]}}"#
    ))
}

/// What the server says from the change of settings to the answer
/// of a request that follows it after `pause` milliseconds.
fn after_change(session: &Session, answers: Vec<Vec<u8>>, pause: u64) -> Vec<String> {
    session.step(framed(CHANGED), 0);
    let mut got = Vec::new();
    for answer in answers {
        got.extend(until(session, ASKS));
        session.step(answer, 0);
    }
    thread::sleep(Duration::from_millis(pause));
    session.step(framed(&request(Some(7), "$sync")), 0);
    got.extend(until(session, r#""id":7"#));
    got
}

/// When one folder has other settings than before, gopls makes the
/// views of all folders anew, in the order of the folders, and loads
/// each. The new views are the views of their folders: a file that is
/// opened then asks for no other.
#[test]
fn every_view_is_made_anew_when_one_folder_has_other_settings() {
    let (root, path) = answering();
    let (one, two) = (format!("{path}/one"), format!("{path}/two"));
    fs::create_dir_all(&one).unwrap();
    fs::create_dir_all(&two).unwrap();
    let mut session = asking(&root, &one);
    session.step(framed(&comes(&two)), 0);
    until(&session, ASKS);
    session.step(done(2), 0);
    until(&session, r#""id":5"#);
    session.step(framed(&open(&one)), 0);
    let got = after_change(&session, vec![done(3), saying(4, FLAGS), done(5)], 300);
    let said = |parts: [&str; 2]| {
        let holds = |body: &&String| parts.iter().all(|part| body.contains(part));
        got.iter().filter(holds).count()
    };
    let made = [("(#3)", "/one\\n"), ("(#4)", "/two\\n")]
        .map(|(number, directory)| said(["Created View", number]) + said([number, directory]));
    let loaded = [r#"view_id=\"3\""#, r#"view_id=\"4\""#].map(|view| said(["Load #", view]));
    assert_eq!(
        (made, loaded.map(|count| count > 0)),
        ([2, 2], [true, true]),
        "{got:?}"
    );
    session.step(framed(&open(&two)), 0);
    session.step(framed(&request(Some(8), "$sync")), 0);
    let got = until(&session, r#""id":8"#);
    let asks = |body: &String| body.contains("views made for open files");
    assert!(!got.iter().any(asks), "{got:?}");
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}

/// Where gopls would watch the files of its views itself after a
/// change of settings, and where it would make a view anew for an
/// open file that the view of its folder does not build, the server
/// says that it does not.
#[test]
fn what_is_not_built_of_changed_settings_is_said() {
    const MARKS: [&str; 2] = [
        "rgopls: the setting fileWatcher is not built yet",
        "rgopls: views made for open files are not built yet",
    ];
    let (root, path) = answering();
    let mut session = asking(&root, &path);
    let opens = open(&path).replace(r"package a\n", r"//go:build windows\n\npackage a\n");
    session.step(framed(&opens), 0);
    // The first of the open file is said when it is opened.
    let answers = vec![saying(2, r#""fileWatcher":"poll""#), saying(3, FLAGS)];
    let got = after_change(&session, answers, 0);
    let count = |mark: &str| got.iter().filter(|body| body.contains(mark)).count();
    assert_eq!(MARKS.map(count), [1, 2], "{got:?}");
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}
