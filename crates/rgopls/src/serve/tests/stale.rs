//! Tests of the packages a change makes stale: which of them the
//! server drops, and what it asks the `go` command to list again,
//! in the order gopls asks. The recorded sessions hold the same with
//! the answers of gopls; these cases name each rule.

use std::fs;

use super::unbuilt::{
    APART, AT_ONCE, DECLINED, LOAD, MINE, PLAIN, THEIRS, UNCHECKED, changes, count, far, heard,
    listen_for, opens, own, package, staged,
};
use super::views::viewed;

/// A setting that has a view diagnosed in full a little after its
/// changed files.
const SOON: &str = r#""diagnosticsDelay":"50ms""#;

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
/// lists, the steps before the change, the change, and what the `go`
/// command is asked to list for the change, with `$F` for the folder.
type Change = (String, Vec<String>, String, &'static [&'static str]);

/// The package of the folder's module, asked for by its path.
const OWN: &str = "example.com/m";

/// The package from elsewhere, asked for by its path.
const FAR: &str = "example.com/far";

/// Changes to the files of the user's own package, and what the `go`
/// command is asked after them.
fn changes_to_a_package() -> Vec<Change> {
    let plain = || opens(FOLDER, "a.go", PLAIN);
    let beside = || opens(FOLDER, "b.go", PLAIN);
    let (module, saved) = (opens_module(FOLDER), saves_module(FOLDER));
    let (same, other) = (r"package a\n\nvar x int\n", r"package b\n");
    let imports = r#"package a\n\nimport \"fmt\"\n"#;
    // The package as the command lists it under another name of the
    // folder.
    let linked = package(OWN, "link", r#""a.go""#, MINE);
    // A second package with a file in the folder.
    let second = package("example.com/m/n", "m", r#""n.go""#, MINE);
    let two = format!("{}\n{second}", own());
    // The package of the tests of the user's own, built for them.
    let tests = package(
        "example.com/m_test [example.com/m.test]",
        "m",
        r#""a_test.go""#,
        &format!(r#"{MINE},"ForTest":"example.com/m""#),
    );
    // A file in a directory that is not there, for which Go makes a
    // package up when the command lists none.
    let nowhere = || opens(FOLDER, "nodir/a.go", PLAIN);
    vec![
        // The module file is saved with another text: every package
        // is stale, and the view is asked for all of them anew.
        (own(), vec![], module.clone(), &[]),
        (own(), vec![module], saved, &["$F/... builtin"]),
        // A file of a package says the same, other imports, or
        // another package: its package is stale, and with another
        // package those of the files beside it.
        (own(), vec![], plain(), &[]),
        (
            two.clone(),
            vec![plain()],
            changes(FOLDER, "a.go", same),
            &[],
        ),
        (
            two.clone(),
            vec![plain()],
            changes(FOLDER, "a.go", imports),
            &[OWN],
        ),
        (
            two,
            vec![plain()],
            changes(FOLDER, "a.go", other),
            &["example.com/m example.com/m/n"],
        ),
        // The package made up for a file is stale with it, and not
        // asked for by a path.
        (
            far(""),
            vec![nowhere()],
            changes(FOLDER, "nodir/a.go", other),
            &["file=$F/nodir/a.go"],
        ),
        // A file comes beside the files of a package, by whatever
        // name the directory goes there.
        (own(), vec![], beside(), &[OWN, "file=$F/b.go"]),
        (linked, vec![], beside(), &[OWN, "file=$F/b.go"]),
        (far(""), vec![], beside(), &["file=$F/b.go"]),
        // A package built for a test is asked for with the package it
        // tests, and the paths are asked for in their order.
        (
            format!("{}\n{tests}", own()),
            vec![opens(FOLDER, "a_test.go", PLAIN)],
            changes(FOLDER, "a_test.go", imports),
            &["example.com/m example.com/m_test"],
        ),
    ]
}

/// Changes to a file without a package that may mend a package from
/// elsewhere, and what the `go` command is asked after them.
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
    let holding = package(FAR, "far", mine, &format!("{THEIRS}{lacks}"));
    let grows = changes(FOLDER, APART, r"package a\n\nvar x int\n");
    let moves = changes(FOLDER, APART, r"package b\n");
    let asked: &[&str] = &["file=$F/_x/a.go"];
    let again: &[&str] = &[FAR, "file=$F/_x/a.go"];
    vec![
        // A file loses an import while a package has an error.
        (far(""), vec![apart(imports)], unimports(), asked),
        (far(erring), vec![], apart(imports), asked),
        (far(erring), vec![apart(imports)], unimports(), again),
        // A file is new to the view while a package lacks an import:
        // one that is opened, whatever it is, and one that says
        // another package, but none the view read with a package.
        (far(""), vec![], apart(PLAIN), asked),
        (lacking(), vec![], apart(PLAIN), again),
        // A package beside it that lacks none is not asked for.
        (
            format!("{}\n{}", lacking(), own()),
            vec![],
            apart(PLAIN),
            again,
        ),
        (
            lacking(),
            vec![],
            opens(FOLDER, "a.txt", PLAIN),
            &[FAR, "file=$F/a.txt"],
        ),
        (lacking(), vec![apart(PLAIN)], grows, &[]),
        (lacking(), vec![apart(PLAIN)], moves, again),
        (
            format!("{holding}\n{gone}"),
            vec![],
            opens(FOLDER, "a.go", PLAIN),
            &[],
        ),
    ]
}

/// What the `go` command was asked to list in the loads that the
/// messages `got` log, with `$F` for `folder`.
fn asked(got: &[String], folder: &str) -> Vec<String> {
    let query = |body: &String| {
        let (_, rest) = body.split_once("query=[")?;
        let (query, _) = rest.split_once(']')?;
        Some(query.replace(folder, FOLDER))
    };
    let loads = got.iter().filter(|body| body.contains(LOAD));
    loads.filter_map(query).collect()
}

/// What the `go` command is asked to list after the `change` in a
/// session with the settings `settings`.
fn asks(settings: &str, (listing, before, change, want): &Change) -> Vec<String> {
    let (root, path) = staged(listing, "");
    let folder = format!("{path}/m");
    let placed = |step: &String| step.replace(FOLDER, &folder);
    let (mut session, _) = viewed(&root, &folder, settings);
    let before: Vec<String> = before.iter().map(placed).collect();
    heard(&session, &before, (8, 300));
    let mut got = heard(&session, &[placed(change)], (9, 300));
    listen_for(&session, &mut got, |got| {
        asked(got, &folder).len() >= want.len()
    });
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
    asked(&got, &folder)
}

/// After a change that may give a file another package or other
/// imports, the packages the change may touch are dropped, and the
/// `go` command is asked for them again by their paths when the view
/// is next diagnosed: before it is asked about the open files that
/// have no package then.
#[test]
fn packages_that_a_change_makes_stale_are_asked_for_again() {
    let cases = changes_to_a_package()
        .into_iter()
        .chain(changes_that_mend());
    for (number, case) in cases.enumerate() {
        assert_eq!(asks(AT_ONCE, &case), case.3, "{number} {}", case.2);
    }
}

/// When the view is diagnosed in full a little after a change, the
/// `go` command is asked about the changed file first, which lost
/// its package or never had one, and then for the stale packages.
/// A file that the `go` command leaves out has to wait.
#[test]
fn a_changed_file_is_asked_about_before_stale_packages() {
    let imports = changes(FOLDER, "a.go", r#"package a\n\nimport \"fmt\"\n"#);
    let gone = r#"{"ImportPath":"example.com/gone","DepOnly":true,"Error":{"Err":"none"}}"#;
    let lacking = format!("{}\n{gone}", far(r#","Imports":["example.com/gone"]"#));
    let cases: [Change; 3] = [
        (
            own(),
            vec![opens(FOLDER, "a.go", PLAIN)],
            imports,
            &["file=$F/a.go", OWN],
        ),
        (
            own(),
            vec![],
            opens(FOLDER, "b.go", PLAIN),
            &["file=$F/b.go", OWN],
        ),
        (
            lacking,
            vec![],
            opens(FOLDER, APART, PLAIN),
            &[FAR, "file=$F/_x/a.go"],
        ),
    ];
    for case in cases {
        assert_eq!(asks(SOON, &case), case.3, "{}", case.2);
    }
}

/// A package that is dropped and does not come back is no longer one
/// the view works on, with other packages left or none: nothing is
/// said of its types after the change.
#[test]
fn a_package_that_stays_away_is_not_worked_on() {
    for listing in [own(), format!("{}\n{}", own(), far(""))] {
        // Asked about a file, the command lists a package without it.
        let (root, path) = staged(&listing, &far(""));
        fs::write(root.join("again"), "").unwrap();
        // The file imports `C`, so that the server says where it
        // would check the types of its package.
        fs::write(root.join("m/a.go"), "package a\n\nimport \"C\"\n").unwrap();
        let folder = format!("{path}/m");
        let (mut session, _) = viewed(&root, &folder, AT_ONCE);
        let before = heard(&session, &[opens(&folder, "a.go", DECLINED)], (8, 300));
        let imports = changes(&folder, "a.go", r#"package a\n\nimport \"fmt\"\n"#);
        let mut after = heard(&session, &[imports], (9, 300));
        listen_for(&session, &mut after, |got| asked(got, &folder).len() >= 2);
        // What the diagnosis says of types comes after its loads.
        after.extend(heard(&session, &[], (60, 100)));
        assert_eq!(session.end(true).code, 0);
        assert_eq!(count(&before, UNCHECKED), 1, "{listing} {before:?}");
        assert_eq!(asked(&after, &folder), [OWN, "file=$F/a.go"], "{listing}");
        assert_eq!(count(&after, UNCHECKED), 0, "{listing} {after:?}");
        fs::remove_dir_all(root).unwrap();
    }
}
