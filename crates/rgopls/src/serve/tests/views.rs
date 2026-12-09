//! What no recording holds of folders: how the `go` command is looked
//! for in a `PATH` of several directories, and the order of the
//! folders without a view.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

use json::Value;

use super::sessions::{LIMIT, SILENCE, Session, done, framed, request, take};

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

/// A `go` command that tells the Go environment of a folder and lists
/// no package.
const ANSWERS: &str = r#"#!/bin/sh
case "$*" in
env*) printf '{"GOOS":"linux","GOARCH":"amd64"}\n' ;;
*ReleaseTags*) printf '[go1.1 go1.27]\n' ;;
*GOARCH*) printf 'amd64 gc\n' ;;
version) printf 'go version go1.27.0 linux/amd64\n' ;;
esac
"#;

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

/// What a server whose `PATH` holds `dirs` says when its work on
/// `folder` ends, after a `didOpen` there that is answered with
/// `count` messages.
fn ended_in(dirs: &[&Path], folder: &str, count: usize) -> String {
    let path = env::join_paths(dirs).unwrap();
    let mut session = Session::start_in(Some(path));
    assert_eq!(session.step(framed(INITIALIZE), 1).len(), 1);
    assert_eq!(
        session.step(framed(&request(None, "initialized")), 0).len(),
        0
    );
    let told = session.step(framed(&open(folder)), count);
    assert_eq!(session.end(true).code, 0);
    assert_eq!(told.iter().find(|body| *body == SILENCE), None);
    let mut said = told.iter().map(|body| message(body));
    said.find(|text| text.ends_with("loading packages.") || text.starts_with("Error loading"))
        .unwrap()
}

/// Why a server whose `PATH` holds `dirs` has no view of `folder`: it
/// says so when the work on the folder ends.
fn reason_in(dirs: &[&Path], folder: &str) -> String {
    // The start and the end of the work, the folders without a view,
    // and the diagnostics of the file.
    let ended = ended_in(dirs, folder, 4);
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
    // The start of the work, the new view, the load that lists
    // nothing, why that is a failure, the end of the work, and that
    // the open file is not looked at.
    const VIEW: usize = 6;
    let root = recorded::scratch("views").unwrap();
    recorded::program(&root.join("go"), ANSWERS).unwrap();
    let folder = root.to_str().unwrap();
    let finished = "Finished loading packages.";
    assert_eq!(ended_in(&[&root], folder, VIEW), finished);
    // What the last command prints is not looked at, but it must not
    // fail.
    let silent = ANSWERS.replace("printf 'go version", ": 'go version");
    recorded::program(&root.join("go"), &silent).unwrap();
    assert_eq!(ended_in(&[&root], folder, VIEW), finished);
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

/// What the server of `session` sends up to a message that holds
/// `mark`, that one too.
fn until(session: &Session, mark: &str) -> Vec<String> {
    let mut got = Vec::new();
    while !got.last().is_some_and(|body: &String| body.contains(mark)) {
        let body = take(&session.from_server, 1).pop();
        assert_ne!(body.as_deref(), Some(SILENCE), "{got:?}");
        got.extend(body);
    }
    got
}

/// What a server sends until its work on a folder ends.
const LOADED: &str = "Finished loading packages.";

/// A request no server knows, which is answered when everything
/// before it is done.
const SYNC: &str = r#"{"jsonrpc":"2.0","id":9,"method":"$sync"}"#;

/// A new directory with a `go` command that answers, and its path as
/// text.
fn answering() -> (PathBuf, String) {
    let root = recorded::scratch("views").unwrap();
    recorded::program(&root.join("go"), ANSWERS).unwrap();
    let path = root.to_str().unwrap().to_owned();
    (root, path)
}

/// Starts a server with the `go` command of `root` for the one folder
/// `folder` and the settings `wishes`, the members of an object, and
/// returns it with what it sends until the folder has its view.
fn viewed(root: &Path, folder: &str, wishes: &str) -> (Session, Vec<String>) {
    let session = started(root, folder, wishes, "{}");
    let got = until(&session, LOADED);
    (session, got)
}

/// Starts a server with the `go` command of `root` for the one folder
/// `folder`, the settings `wishes` and an editor that can do what
/// `capabilities` says.
fn started(root: &Path, folder: &str, wishes: &str, capabilities: &str) -> Session {
    let initialize = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"workspaceFolders":"#,
            r#"[{{"uri":"file://{}","name":"f"}}],"initializationOptions":{{{}}},"capabilities":{}}}}}"#,
        ),
        folder, wishes, capabilities
    );
    let session = Session::start_in(Some(root.into()));
    assert_eq!(session.step(framed(&initialize), 1).len(), 1);
    session.step(framed(&request(None, "initialized")), 0);
    session
}

/// What the server says of the files of a folder that the setting
/// `templateExtensions` names is not built, and it looks for them as
/// gopls does: in every directory below, by what follows the last dot
/// of a name, and never for a name without one.
#[test]
fn template_files_are_looked_for_in_the_whole_folder() {
    const MARK: &str = "rgopls: template files in a folder are not built yet";
    let (root, path) = answering();
    for file in ["deep/sub/x.tmpl", "flat/plain", "flat/a.txt"] {
        let file = root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "{{.}}\n").unwrap();
    }
    let cases = [
        ("deep", r#"["tmpl"]"#, true),
        ("flat", r#"["","tmpl"]"#, false),
        ("flat", r#"["txt"]"#, true),
    ];
    for (folder, extensions, found) in cases {
        let wishes = format!(r#""templateExtensions":{extensions}"#);
        let (mut session, got) = viewed(&root, &format!("{path}/{folder}"), &wishes);
        assert_eq!(session.end(true).code, 0);
        assert_eq!(
            got.iter().any(|body| body.contains(MARK)),
            found,
            "{folder} {extensions}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

/// A `go.work` file may name a directory by its whole path, and the
/// module file there counts.
#[test]
fn a_workspace_file_may_use_a_whole_path() {
    let (root, path) = answering();
    fs::create_dir_all(root.join("w")).unwrap();
    fs::create_dir_all(root.join("m")).unwrap();
    fs::write(root.join("w/go.work"), format!("use {path}/m\n")).unwrap();
    fs::write(root.join("m/go.mod"), "module example.com/m\n").unwrap();
    let (mut session, got) = viewed(&root, &format!("{path}/w"), "");
    assert_eq!(session.end(true).code, 0);
    let missing = got
        .iter()
        .find(|body| body.contains("does not contain a module"));
    assert_eq!(missing, None);
    fs::remove_dir_all(root).unwrap();
}

/// A module file the editor has open is there for a `go.work` file
/// that uses its directory, whatever is on disk. The server says that
/// it does not look at open files for a new view.
#[test]
fn an_open_module_file_is_there_for_the_workspace() {
    let (root, path) = answering();
    fs::create_dir_all(root.join("w")).unwrap();
    fs::write(root.join("w/go.work"), "use ./gone\n").unwrap();
    let session = Session::start_in(Some(root.clone().into()));
    assert_eq!(session.step(framed(INITIALIZE), 1).len(), 1);
    let gomod = open(&format!("{path}/w/gone")).replace("a.go", "go.mod");
    let steps = [request(None, "initialized"), gomod, SYNC.to_owned()];
    for step in steps {
        session.step(framed(&step), 0);
    }
    until(&session, r#""id":9"#);
    let added = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"workspace/didChangeWorkspaceFolders","params":{{"event":"#,
            r#"{{"added":[{{"uri":"file://{}/w","name":"w"}}],"removed":[]}}}}}}"#,
        ),
        path
    );
    session.step(framed(&added), 0);
    let got = until(&session, LOADED);
    let holds = |text: &str| got.iter().any(|body| body.contains(text));
    let marks = [
        "a view of a session whose files were opened is not built yet",
        "does not contain a module",
    ];
    assert_eq!(marks.map(holds), [true, false], "{got:?}");
    fs::remove_dir_all(root).unwrap();
}

/// Where gopls would make a view for an open file that the view of
/// its folder does not build, and where it would ask a view for its
/// packages anew because a saved file may be one the setting
/// `workspaceFiles` names, the server says that it does not.
#[test]
fn what_is_not_built_of_open_files_is_said() {
    const MARKS: [&str; 2] = [
        "rgopls: views made for open files are not built yet",
        "rgopls: saved files in a view with workspaceFiles are not built yet",
    ];
    let (root, path) = answering();
    let cases = [
        ("", r"package a\n", [false, false]),
        ("", r"//go:build windows\n\npackage a\n", [true, false]),
        (
            r#""workspaceFiles":["**/*.x"]"#,
            r"package a\n",
            [false, true],
        ),
    ];
    for (wishes, text, want) in cases {
        let (mut session, _) = viewed(&root, &path, wishes);
        let opens = open(&path).replace(r"package a\n", text);
        let saves = format!(
            concat!(
                r#"{{"jsonrpc":"2.0","method":"textDocument/didSave","params":"#,
                r#"{{"textDocument":{{"uri":"file://{}/a.go"}}}}}}"#,
            ),
            path
        );
        for step in [&opens, &saves, SYNC] {
            session.step(framed(step), 0);
        }
        let got = until(&session, r#""id":9"#);
        assert_eq!(session.end(true).code, 0);
        let holds = |mark: &str| got.iter().any(|body| body.contains(mark));
        assert_eq!(MARKS.map(holds), want, "{wishes} {text}");
    }
    fs::remove_dir_all(root).unwrap();
}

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
