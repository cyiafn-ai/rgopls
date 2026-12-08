//! What no recording holds of folders: a machine with a `go` command,
//! and how the command is looked for in `PATH`.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use json::Value;

use super::sessions::{Session, framed, request};

/// An editor that announces nothing.
const INITIALIZE: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#;

/// It opens a file, of whose directory the server then wants a view.
const OPEN: &str = concat!(
    r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":"#,
    r#"{"uri":"file:///x/a.go","languageId":"go","version":1,"text":"package a\n"}}}"#,
);

/// What gopls says of a machine without a `go` command.
const NO_GO: &str = concat!(
    "err: go command required, not found: ",
    r#"exec: "go": executable file not found in $PATH: stderr: "#,
);

/// What Go says of a command in a directory that is not absolute.
const RELATIVE: &str =
    r#"err: exec: "go": cannot run executable found relative to current directory: stderr: "#;

/// What the server here says where gopls would run the command.
const NOT_BUILT: &str = "rgopls: views of folders are not built yet";

/// The text of the message `body` for the user or the log.
fn message(body: &str) -> String {
    let body = json::parse(body.as_bytes()).unwrap();
    let message = body.get("params").and_then(|params| params.get("message"));
    message.and_then(Value::as_str).unwrap().to_owned()
}

/// Why a server whose `PATH` holds `dirs` has no view of a folder: it
/// says so when the work on the folder ends.
fn reason(dirs: &[&Path]) -> String {
    let path = env::join_paths(dirs).unwrap();
    let mut session = Session::start_in(Some(path));
    assert_eq!(session.step(framed(INITIALIZE), 1).len(), 1);
    assert_eq!(
        session.step(framed(&request(None, "initialized")), 0).len(),
        0
    );
    // The start and the end of the work, the folders without a view,
    // and the diagnostics of the file.
    let told = session.step(framed(OPEN), 4);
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
    assert_eq!(reason(&[&none, &plain, &dir, &bin]), NOT_BUILT);
    let near = relative(&bin);
    assert_eq!(reason(&[&none, &near, &bin]), RELATIVE);
    assert_eq!(reason(&[&bin, &near]), NOT_BUILT);
    // A file that only its group or only others may run is one too.
    for mode in [0o010, 0o001] {
        fs::set_permissions(plain.join("go"), fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(reason(&[&plain]), NOT_BUILT, "{mode:o}");
    }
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
