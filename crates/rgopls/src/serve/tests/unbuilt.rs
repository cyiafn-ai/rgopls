//! Tests of what the server says it has not built of the packages of
//! a view, where gopls says nothing and no recording can be compared:
//! the types it would check, and the packages a change makes stale.

use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::time::Duration;
use std::{fs, thread};

use super::sessions::{Session, framed, request};
use super::views::{answering, open, until, viewed};

/// What the server says where gopls checks the types of packages.
const UNCHECKED: &str = "rgopls: checking the types of packages is not built yet";

/// What the server says where gopls drops packages from its graph to
/// ask the `go` command for them again.
const UNSETTLED: &str = "rgopls: changes to the files of loaded packages are not built yet";

/// What a file without a package is told.
const NONE: &str = "No packages found for open file ";

/// What the server logs of every load.
const LOAD: &str = "go/packages.Load #";

/// The module of the folder `$R/m`, as a member of a package the `go`
/// command lists: the user's own.
const MINE: &str =
    r#","Module":{"Path":"example.com/m","Main":true,"Dir":"$R/m","GoMod":"$R/m/go.mod"}"#;

/// A module elsewhere, which is not the user's own.
const THEIRS: &str =
    r#","Module":{"Path":"example.com/far","Dir":"$R/far","GoMod":"$R/far/go.mod"}"#;

/// A package as the `go` command lists it: its ID, its directory
/// `dir` below `$R`, its files as the elements of a list, and more
/// members.
fn package(id: &str, dir: &str, files: &str, more: &str) -> String {
    format!(
        concat!(
            r#"{{"Dir":"$R/{}","ImportPath":"{}","Name":"a","GoFiles":[{}],"#,
            r#""CompiledGoFiles":[{}]{}}}"#,
        ),
        dir, id, files, files, more
    )
}

/// The package of the module in the folder, with its file `a.go`.
fn own() -> String {
    package("example.com/m", "m", r#""a.go""#, MINE)
}

/// A package of the module elsewhere, with more members.
fn far(more: &str) -> String {
    package(
        "example.com/far",
        "far",
        r#""far.go""#,
        &format!("{THEIRS}{more}"),
    )
}

/// The package the `go` command makes for the file `a.go` of the
/// folder when it is asked about that file.
fn named() -> String {
    package("command-line-arguments", "m", r#""$R/m/a.go""#, "")
}

/// A setting that keeps the server from diagnosing a view in full
/// after a change, so that what it says then comes of the change
/// alone.
const NEVER: &str = r#""diagnosticsDelay":"1h""#;

/// A setting that has a view diagnosed in full at once.
const AT_ONCE: &str = r#""diagnosticsDelay":"0s""#;

/// A directory with a `go` command that lists `listing`, and `named`
/// for a Go file, and with the module `example.com/m` in the folder
/// `m`, whose file `a.go` is of the package `a`. The directory `link`
/// is the folder under another name. Returned with its path as text.
fn staged(listing: &str, named: &str) -> (PathBuf, String) {
    let (root, path) = answering();
    fs::create_dir_all(root.join("m")).unwrap();
    symlink(root.join("m"), root.join("link")).unwrap();
    fs::write(root.join("m/go.mod"), "module example.com/m\n").unwrap();
    fs::write(root.join("m/a.go"), "package a\n").unwrap();
    for (name, text) in [("listing", listing), ("named", named)] {
        if !text.is_empty() {
            fs::write(root.join(name), text.replace("$R", &path)).unwrap();
        }
    }
    (root, path)
}

/// What the server of `session` says up to the answer of a request
/// with the id `id` that follows `steps` after `pause` milliseconds.
/// A change to the files is taken in before the request is answered,
/// but its files are looked at after.
fn heard(session: &Session, steps: &[String], (id, pause): (i64, u64)) -> Vec<String> {
    for step in steps {
        session.step(framed(step), 0);
    }
    thread::sleep(Duration::from_millis(pause));
    session.step(framed(&request(Some(id), "$sync")), 0);
    until(session, &format!(r#""id":{id}"#))
}

/// How many of the messages `got` hold `mark`.
fn count(got: &[String], mark: &str) -> usize {
    got.iter().filter(|body| body.contains(mark)).count()
}

/// The editor gives the open file `file` of the folder `folder` the
/// whole text `text`, written as in JSON.
fn changes(folder: &str, file: &str, text: &str) -> String {
    format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":"#,
            r#"{{"uri":"file://{}/{}","version":2}},"contentChanges":[{{"text":"{}"}}]}}}}"#,
        ),
        folder, file, text
    )
}

/// The editor opens the file `file` of the folder `folder` with the
/// text `text`, written as in JSON.
fn opens(folder: &str, file: &str, text: &str) -> String {
    let opened = open(folder).replace(r"package a\n", text);
    opened.replace("/a.go", &format!("/{file}"))
}

/// The editor closes the file `a.go` of the folder `folder`.
fn closes(folder: &str) -> String {
    format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didClose","params":"#,
            r#"{{"textDocument":{{"uri":"file://{}/a.go"}}}}}}"#,
        ),
        folder
    )
}

/// The text of the file `a.go` on disk.
const PLAIN: &str = r"package a\n";

/// A file that is a program of its own.
const ALONE: &str = r"//go:build ignore\n\npackage main\n";

/// A file in a directory that a view leaves out, so that the `go`
/// command is not asked about it when it changes.
const APART: &str = "_x/a.go";

/// The lists of packages in which the file `a.go` has more than one
/// package, and one in which the package of the folder's module lies
/// elsewhere, each with what `types_that_gopls_would_check_are_said`
/// expects.
fn crowded() -> [(String, Said); 2] {
    // The package with a second file, and the same package as the
    // command builds it for the test of another package: with fewer
    // files, and none the view works on.
    let tested = r#","ForTest":"example.com/z""#;
    let between = [
        package("example.com/m", "m", r#""a.go","b.go""#, MINE),
        package(
            "example.com/m [example.com/z.test]",
            "m",
            r#""a.go""#,
            &format!("{MINE}{tested}"),
        ),
    ];
    let elsewhere = package("example.com/m/q", "q", r#""q.go""#, MINE);
    [(between.join("\n"), ([1, 1], 1)), (elsewhere, ([1, 0], 2))]
}

/// How often the server says it would check types, first when a view
/// has loaded and then when a file is opened, and the number of loads
/// it logged.
type Said = ([usize; 2], usize);

/// How often the server says it would check types in a folder whose
/// `go` command lists `listing`, and `named` for a Go file: when the
/// view has loaded, and then when the file `a.go` is opened with the
/// text `text`, each time before the view is diagnosed in full. With
/// `work` the folder is a workspace of its one module. Returned with
/// the number of loads the server logged.
fn said(listing: &str, named: &str, text: &str, work: bool) -> Said {
    let (root, path) = staged(listing, named);
    let folder = format!("{path}/m");
    if work {
        fs::write(root.join("m/go.work"), "go 1.27\n\nuse .\n").unwrap();
    }
    let (mut session, mut got) = viewed(&root, &folder, NEVER);
    got.extend(heard(&session, &[], (8, 300)));
    let first = count(&got, UNCHECKED);
    got.extend(heard(&session, &[opens(&folder, "a.go", text)], (9, 300)));
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
    ([first, count(&got, UNCHECKED) - first], count(&got, LOAD))
}

/// gopls checks the types of the packages a view works on when it
/// diagnoses the view, and those of the package of an open file that
/// changed before that. The server says so each time: for a package
/// of the module of the folder, wherever it lies, and for the package
/// of an open file that is a program of its own, and not for a
/// package from elsewhere or for one the `go` command made for a file
/// that is no program. A package built for the test of another
/// package is not the package of a file. A file with a package is not
/// asked about.
#[test]
fn types_that_gopls_would_check_are_said() {
    let cases = [
        (own(), String::new(), PLAIN, ([1, 1], 1)),
        (far(""), String::new(), PLAIN, ([0, 0], 2)),
        (far(""), named(), PLAIN, ([0, 0], 2)),
        (far(""), named(), ALONE, ([0, 1], 2)),
    ];
    let more = crowded().map(|(listing, want)| (listing, String::new(), PLAIN, want));
    for (listing, named, text, want) in cases.into_iter().chain(more) {
        let got = said(&listing, &named, text, false);
        assert_eq!(got, want, "{listing} {named} {text}");
    }
}

/// A view of a workspace works on the packages of the modules its
/// `go.work` file uses, like a view of a module, and on no package of
/// another module, whatever files it has, until one of its files is
/// open: the package of an open file is the user's own.
#[test]
fn a_workspace_works_on_the_packages_of_its_modules() {
    let wide = package("example.com/far", "far", r#""$R/m/a.go","far.go""#, THEIRS);
    let cases = [
        (package("example.com/m/q", "q", r#""q.go""#, MINE), [1, 0]),
        (wide.clone(), [0, 1]),
        (format!("{}\n{wide}", own()), [1, 1]),
    ];
    for (listing, want) in cases {
        assert_eq!(said(&listing, "", PLAIN, true).0, want, "{listing}");
    }
}

/// What the server says after the file `a.go`, with the text `text`,
/// and then a second file of a folder with the packages `listing` are
/// opened, up to what it tells the second file, which has no package,
/// and a little longer. Returned with the session and its directory.
fn beside_an_orphan(listing: &str, named: &str, text: &str) -> (Session, PathBuf, Vec<String>) {
    let (root, path) = staged(listing, named);
    let folder = format!("{path}/m");
    let (session, _) = viewed(&root, &folder, AT_ONCE);
    for step in [opens(&folder, "a.go", text), opens(&folder, APART, PLAIN)] {
        session.step(framed(&step), 0);
        // The command is asked about the first file before the
        // second comes: what it lists for one, it lists for both.
        thread::sleep(Duration::from_millis(300));
    }
    let mut got = until(&session, &format!("{NONE}{folder}/{APART}"));
    got.extend(heard(&session, &[], (8, 100)));
    (session, root, got)
}

/// An open file with a package of its own is no file without a
/// package: one with a package the `go` command listed, a program of
/// its own with the package made for it, and the file of the package
/// `builtin`, also after a load that did not list that package. And
/// when a program of its own is closed, the view no longer works on
/// its package.
#[test]
fn files_with_a_package_are_told_nothing() {
    let builtin = package("builtin", "m", r#""a.go""#, "");
    let cases = [
        (own(), String::new(), PLAIN),
        (far(""), named(), ALONE),
        (format!("{}\n{builtin}", far("")), String::new(), PLAIN),
    ];
    for (listing, named, text) in cases {
        let (mut session, root, got) = beside_an_orphan(&listing, &named, text);
        let folder = format!("{}/m", root.display());
        let told = format!("{NONE}{folder}/a.go");
        assert_eq!(count(&got, &told), 0, "{listing} {got:?}");
        if text == ALONE {
            let after = heard(&session, &[closes(&folder)], (9, 300));
            assert_eq!(count(&after, UNCHECKED), 0, "{after:?}");
        }
        assert_eq!(session.end(true).code, 0);
        fs::remove_dir_all(root).unwrap();
    }
}

/// An open file that has only the package the `go` command made for
/// it, and is no program of its own, has no package for gopls. gopls
/// checks the types of that package all the same when it diagnoses
/// the view, and the server says so.
#[test]
fn the_types_of_a_package_made_for_a_file_are_said() {
    let (root, path) = staged(&far(""), &named());
    let folder = format!("{path}/m");
    let (mut session, _) = viewed(&root, &folder, AT_ONCE);
    session.step(framed(&open(&folder)), 0);
    let got = until(&session, UNCHECKED);
    let orphan = until(&session, NONE);
    assert_eq!(session.end(true).code, 0);
    assert_eq!(count(&got, UNCHECKED), 1);
    assert_eq!(orphan.len(), 1, "{orphan:?}");
    fs::remove_dir_all(root).unwrap();
}

/// The editor opens the file `go.mod` of the folder `folder` with a
/// text that the disk does not hold.
fn opens_module(folder: &str) -> String {
    let opened = opens(folder, "go.mod", r"module example.com/m\n\ngo 1.27\n");
    opened.replace(r#""languageId":"go""#, r#""languageId":"go.mod""#)
}

/// The editor saves the file `go.mod` of the folder `folder`.
fn saves_module(folder: &str) -> String {
    format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didSave","params":"#,
            r#"{{"textDocument":{{"uri":"file://{}/go.mod"}}}}}}"#,
        ),
        folder
    )
}

/// The folder of a session, in the steps of a `Change`.
const FOLDER: &str = "$F";

/// A change in a view with packages: the packages the `go` command
/// lists, the steps before the change, the change, and how often gopls
/// drops packages in the steps before and for the change.
type Change = (String, Vec<String>, String, [usize; 2]);

/// Changes to the files of the user's own package, and whether gopls
/// drops packages for them.
fn changes_to_a_package() -> Vec<Change> {
    let plain = || opens(FOLDER, "a.go", PLAIN);
    let beside = || opens(FOLDER, "b.go", PLAIN);
    let (module, saved) = (opens_module(FOLDER), saves_module(FOLDER));
    let (same, other) = (r"package a\n\nvar x int\n", r"package b\n");
    // The package as the command lists it under another name of the
    // folder.
    let linked = package("example.com/m", "link", r#""a.go""#, MINE);
    // A file in a directory that is not there, for which Go makes a
    // package up when the command lists none.
    let nowhere = || opens(FOLDER, "nodir/a.go", PLAIN);
    vec![
        // The module file is saved: every package is asked for anew.
        (own(), vec![], module.clone(), [0, 0]),
        (own(), vec![module], saved, [0, 1]),
        // A file of a package says another package.
        (own(), vec![], plain(), [0, 0]),
        (own(), vec![plain()], changes(FOLDER, "a.go", same), [0, 0]),
        (own(), vec![plain()], changes(FOLDER, "a.go", other), [0, 1]),
        (
            far(""),
            vec![nowhere()],
            changes(FOLDER, "nodir/a.go", other),
            [0, 1],
        ),
        // A file comes beside the files of a package, by whatever
        // name the directory goes there.
        (own(), vec![], beside(), [0, 1]),
        (linked, vec![], beside(), [0, 1]),
        (far(""), vec![], beside(), [0, 0]),
    ]
}

/// Changes to a file without a package that may mend a package from
/// elsewhere, and whether gopls drops packages for them.
fn changes_that_mend() -> Vec<Change> {
    let apart = |text: &str| opens(FOLDER, APART, text);
    let imports = r#"package a\n\nimport \"fmt\"\n"#;
    let unimports = || changes(FOLDER, APART, PLAIN);
    let erring = r#","Error":{"Err":"boom"}"#;
    // The package that is not there follows as the `go` command lists
    // it: without a name.
    let gone = r#"{"ImportPath":"example.com/gone","DepOnly":true,"Error":{"Err":"none"}}"#;
    let lacks = r#","Imports":["example.com/gone"]"#;
    let lacking = || format!("{}\n{gone}", far(lacks));
    // A package that lacks an import and has the file `a.go`.
    let mine = r#""$R/m/a.go""#;
    let holding = package("example.com/far", "far", mine, &format!("{THEIRS}{lacks}"));
    let grows = changes(FOLDER, APART, r"package a\n\nvar x int\n");
    let moves = changes(FOLDER, APART, r"package b\n");
    vec![
        // A file loses an import while a package has an error.
        (far(""), vec![apart(imports)], unimports(), [0, 0]),
        (far(erring), vec![], apart(imports), [0, 0]),
        (far(erring), vec![apart(imports)], unimports(), [0, 1]),
        // A file is new to the view while a package lacks an import:
        // one that is opened, whatever it is, and one that says
        // another package, but none the view read with a package.
        (far(""), vec![], apart(PLAIN), [0, 0]),
        (lacking(), vec![], apart(PLAIN), [0, 1]),
        (lacking(), vec![], opens(FOLDER, "a.txt", PLAIN), [0, 1]),
        (lacking(), vec![apart(PLAIN)], grows, [1, 0]),
        (lacking(), vec![apart(PLAIN)], moves, [1, 1]),
        (
            format!("{holding}\n{gone}"),
            vec![],
            opens(FOLDER, "a.go", PLAIN),
            [0, 0],
        ),
    ]
}

/// After a change that may give a file another package or other
/// imports, gopls drops the packages the change may touch and asks
/// the `go` command for them again. The server keeps its packages
/// and says so.
#[test]
fn packages_that_a_change_makes_stale_are_said() {
    let cases = changes_to_a_package()
        .into_iter()
        .chain(changes_that_mend());
    for (number, (listing, before, change, want)) in cases.enumerate() {
        let (root, path) = staged(&listing, "");
        let folder = format!("{path}/m");
        let placed = |step: &String| step.replace(FOLDER, &folder);
        let (mut session, _) = viewed(&root, &folder, NEVER);
        let before: Vec<String> = before.iter().map(placed).collect();
        // The files of the steps before are looked at before the
        // change comes.
        let pause = if before.is_empty() { 0 } else { 300 };
        let first = count(&heard(&session, &before, (8, pause)), UNSETTLED);
        let then = count(&heard(&session, &[placed(&change)], (9, 0)), UNSETTLED);
        assert_eq!(session.end(true).code, 0);
        assert_eq!([first, then], want, "{number} {change}");
        fs::remove_dir_all(root).unwrap();
    }
}
