//! What no recording holds of folders: how the `go` command is looked
//! for in a `PATH` of several directories, and the order of the
//! folders without a view.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

use json::Value;

use super::sessions::{LIMIT, Session, framed, request};

/// An editor that announces nothing.
const INITIALIZE: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#;

/// The editor opens a file in the directory `folder`, of which the
/// server then wants a view.
fn open(folder: &str) -> String {
    format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":"#,
            r#"{{"uri":"file://{}/a.go","languageId":"go","version":1,"text":"package a\n"}}}}}}"#,
        ),
        folder
    )
}

/// What gopls says of a machine without a `go` command.
const NO_GO: &str = concat!(
    "err: go command required, not found: ",
    r#"exec: "go": executable file not found in $PATH: stderr: "#,
);

/// What Go says of a command in a directory that is not absolute.
const RELATIVE: &str =
    r#"err: exec: "go": cannot run executable found relative to current directory: stderr: "#;

/// What Go says of a command it found: the folder of the file is not
/// there, so the command cannot start in it.
const FOUND: &str = "err: chdir /x: no such file or directory: stderr: ";

/// The text of the message `body` for the user or the log.
fn message(body: &str) -> String {
    let body = json::parse(body.as_bytes()).unwrap();
    let message = body.get("params").and_then(|params| params.get("message"));
    message.and_then(Value::as_str).unwrap().to_owned()
}

/// Why a server whose `PATH` holds `dirs` has no view of the folder
/// `/x`, which is not there.
fn reason(dirs: &[&Path]) -> String {
    reason_in(dirs, "/x")
}

/// Why a server whose `PATH` holds `dirs` has no view of `folder`: it
/// says so when the work on the folder ends.
fn reason_in(dirs: &[&Path], folder: &str) -> String {
    let path = env::join_paths(dirs).unwrap();
    let mut session = Session::start_in(Some(path));
    assert_eq!(session.step(framed(INITIALIZE), 1).len(), 1);
    assert_eq!(
        session.step(framed(&request(None, "initialized")), 0).len(),
        0
    );
    // The start and the end of the work, the folders without a view,
    // and the diagnostics of the file.
    let told = session.step(framed(&open(folder)), 4);
    assert_eq!(session.end(true).code, 0);
    let ended = message(&told[1]);
    let reason = ended.strip_prefix("Error loading packages: ");
    reason.unwrap().to_owned()
}

/// `path`, which is absolute, as a path from the working directory.
fn relative(path: &Path) -> PathBuf {
    let here = env::current_dir().unwrap();
    // The root is one of the components.
    let up = "../".repeat(here.components().count() - 1);
    Path::new(&up).join(path.strip_prefix("/").unwrap())
}

/// The command is the first file named `go` in a directory of `PATH`
/// that somebody may run. Go refuses to run it from a directory that
/// is not absolute, and does not look further then.
#[test]
fn the_go_command_is_looked_for_as_go_does() {
    let root = recorded::scratch("views").unwrap();
    let [bin, plain, dir, none] = ["bin", "plain", "dir", "none"].map(|name| root.join(name));
    for made in [&bin, &plain, &dir.join("go"), &none] {
        fs::create_dir_all(made).unwrap();
    }
    for (holder, mode) in [(&bin, 0o755), (&plain, 0o644)] {
        let file = holder.join("go");
        fs::write(&file, "").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    }
    assert_eq!(reason(&[]), NO_GO);
    assert_eq!(reason(&[&none, &plain, &dir]), NO_GO);
    assert_eq!(reason(&[&none, &plain, &dir, &bin]), FOUND);
    let near = relative(&bin);
    assert_eq!(reason(&[&none, &near, &bin]), RELATIVE);
    assert_eq!(reason(&[&bin, &near]), FOUND);
    // A file that only its group or only others may run is one too.
    for mode in [0o010, 0o001] {
        fs::set_permissions(plain.join("go"), fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(reason(&[&plain]), FOUND, "{mode:o}");
    }
    fs::remove_dir_all(root).unwrap();
}

/// A `go` command that tells the Go environment of a folder leads to
/// the view of it, which gopls makes and loads and the server here
/// does not yet. No recording holds it: a session of gopls goes on
/// with the load.
#[test]
fn a_go_command_that_answers_leads_to_the_view() {
    const ANSWERS: &str = r#"#!/bin/sh
case "$1" in
env) printf '{"GOOS":"linux","GOARCH":"amd64"}\n' ;;
list) printf '[go1.1 go1.27]\n' ;;
version) printf 'go version go1.27.0 linux/amd64\n' ;;
esac
"#;
    let root = recorded::scratch("views").unwrap();
    recorded::program(&root.join("go"), ANSWERS).unwrap();
    let folder = root.to_str().unwrap();
    assert_eq!(
        reason_in(&[&root], folder),
        "rgopls: views of folders are not built yet"
    );
    // What the last command prints is not looked at, but it must not
    // fail.
    let silent = ANSWERS.replace("printf 'go version", ": 'go version");
    recorded::program(&root.join("go"), &silent).unwrap();
    assert_eq!(
        reason_in(&[&root], folder),
        "rgopls: views of folders are not built yet"
    );
    let failing = ANSWERS.replace("printf 'go version", "exit 4 'go version");
    recorded::program(&root.join("go"), &failing).unwrap();
    assert_eq!(reason_in(&[&root], folder), "err: exit status 4: stderr: ");
    fs::remove_dir_all(root).unwrap();
}

/// A request that is cancelled while the `go` command runs for it
/// gives the command up, and the reason says so with what the command
/// had written.
#[test]
fn a_cancelled_request_gives_its_go_command_up() {
    // The command says when it runs, and ends by itself after a
    // while: a server that does not give it up fails the test and
    // leaves nothing behind.
    const SLOW: &str = concat!(
        "#!/bin/sh\necho waiting >&2\n: > \"${0%/*}/started\"\n",
        "i=0\nwhile [ $i -lt 3000000 ]; do i=$((i+1)); done\n",
    );
    const CANCEL: &str = r#"{"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":7}}"#;
    let root = recorded::scratch("views").unwrap();
    recorded::program(&root.join("go"), SLOW).unwrap();
    let mut session = Session::start_in(Some(root.clone().into_os_string()));
    assert_eq!(session.step(framed(INITIALIZE), 1).len(), 1);
    let initialized = request(None, "initialized");
    assert_eq!(session.step(framed(&initialized), 0).len(), 0);
    let asks = open(root.to_str().unwrap()).replacen('{', r#"{"id":7,"#, 1);
    // The start of the work on the folder.
    assert_eq!(session.step(framed(&asks), 1).len(), 1);
    let started = root.join("started");
    let running = recorded::within(LIMIT, move || {
        while !started.exists() {
            thread::sleep(Duration::from_millis(1));
        }
    });
    assert_eq!(running, Some(()));
    // The end of the work, the diagnostics of the file and the answer.
    let told = session.step(framed(CANCEL), 3);
    assert_eq!(session.end(true).code, 0);
    let ended = told.iter().find(|body| body.contains("Error loading"));
    assert_eq!(
        message(ended.unwrap()),
        "Error loading packages: err: context canceled: stderr: waiting\n"
    );
    fs::remove_dir_all(root).unwrap();
}

/// gopls lists the folders it has no view of in the order of a Go
/// map, which a recording cannot hold. Here each is listed once, where
/// it was first tried, under the URI the editor wrote.
#[test]
fn folders_without_a_view_are_listed_as_first_tried() {
    let uris = ["file:///w/b", "file:///w/a", "file:///w/b", "file:///w/%61"];
    let folders: Vec<String> = uris
        .iter()
        .map(|uri| format!(r#"{{"uri":"{uri}","name":"w"}}"#))
        .collect();
    let initialize = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"workspaceFolders":[{}],"capabilities":{{}}}}}}"#,
        folders.join(",")
    );
    let mut session = Session::start();
    assert_eq!(session.step(framed(&initialize), 1).len(), 1);
    // The start and the end of the work on each folder, and the list.
    let told = session.step(framed(&request(None, "initialized")), 9);
    assert_eq!(session.end(true).code, 0);
    let want = format!(
        "Error loading workspace folders (expected 4, got 0)\n\
         failed to load view for file:///w/b: {NO_GO}\n\
         failed to load view for file:///w/a: {NO_GO}\n\
         failed to load view for file:///w/%61: {NO_GO}\n"
    );
    assert_eq!(message(told.last().unwrap()), want);
}
