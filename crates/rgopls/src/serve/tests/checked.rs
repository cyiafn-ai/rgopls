//! Tests of where the server checks the types of the packages of a
//! view and where it says that it does not, or that it does not run
//! gopls's `go mod tidy`: what no recording can be compared with.

use std::fs;

use super::unbuilt::{AT_ONCE, MINE, UNCHECKED, count, heard, listen_for, own, package, staged};
use super::views::viewed;

/// What the server says where gopls's `go mod tidy` may speak.
const UNTIDIED: &str = "rgopls: tidying go.mod files is not built yet";

/// What marks an error of the type checker in what an editor is told.
const COMPILER: &str = r#""source":"compiler""#;

/// What the server says when the view of a folder whose `go` command
/// lists `listing` is diagnosed in full, with the text `text` in the
/// file `a.go` and the text `gomod` in the `go.mod` file.
fn diagnosed(listing: &str, text: &str, gomod: &str) -> Vec<String> {
    let (root, path) = staged(listing, "");
    fs::write(root.join("m/a.go"), text).unwrap();
    fs::write(root.join("m/go.mod"), gomod).unwrap();
    let folder = format!("{path}/m");
    let (mut session, mut got) = viewed(&root, &folder, AT_ONCE);
    got.extend(heard(&session, &[], (8, 300)));
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
    got
}

/// What marks the news that a file has nothing wrong with it.
const EMPTIED: &str = r#""diagnostics":[]"#;

/// A `go.mod` file that requires nothing.
const ALONE: &str = "module example.com/m\n";

/// A file with an error of types.
const WRONG: &str = "package a\n\nvar x int = \"\"\n";

/// A package the checker checks is told what is wrong with it, and
/// the server has nothing to say that it has not built.
#[test]
fn a_package_that_is_checked_is_told_its_errors() {
    let got = diagnosed(&own(), WRONG, ALONE);
    assert_eq!(count(&got, COMPILER), 1, "{got:?}");
    assert_eq!(count(&got, UNCHECKED), 0, "{got:?}");
    assert_eq!(count(&got, UNTIDIED), 0, "{got:?}");
}

/// A package is left unchecked, and the server says so, when the
/// `go` command found something wrong with it or with a package it
/// depends on, which gopls tells with the errors of types, when a
/// file of it is not there, and when the checker declines it.
#[test]
fn a_package_that_is_not_checked_is_said() {
    let failed = r#","Error":{"Pos":"","Err":"boom"}"#;
    let below = r#","DepsErrors":[{"ImportStack":[],"Pos":"","Err":"boom"}]"#;
    let cases = [
        (
            package(
                "example.com/m",
                "m",
                r#""a.go""#,
                &format!("{MINE}{failed}"),
            ),
            WRONG,
        ),
        (
            package("example.com/m", "m", r#""a.go""#, &format!("{MINE}{below}")),
            WRONG,
        ),
        (
            package("example.com/m", "m", r#""a.go","gone.go""#, MINE),
            WRONG,
        ),
        (own(), "package a\n\nimport \"C\"\n"),
    ];
    for (listing, text) in cases {
        let got = diagnosed(&listing, text, ALONE);
        assert_eq!(count(&got, COMPILER), 0, "{listing} {got:?}");
        assert_eq!(count(&got, UNCHECKED), 1, "{listing} {got:?}");
    }
}

/// gopls runs `go mod tidy` when it diagnoses a view that works on a
/// package, and tells what that would change. The server says that
/// it does not where that may be something: when a `go.mod` file of
/// the view requires a module, and when a package the view works on
/// imports one that is missing.
#[test]
fn tidying_is_said_where_it_may_change_something() {
    // The `go` command lists a package it does not find without a
    // name, and with what is wrong.
    let lacking = format!(
        "{}\n{}",
        package(
            "example.com/m",
            "m",
            r#""a.go""#,
            &format!(r#"{MINE},"Imports":["example.com/gone"]"#),
        ),
        r#"{"ImportPath":"example.com/gone","Error":{"Pos":"","Err":"no required module"}}"#,
    );
    let requires = "module example.com/m\n\nrequire example.com/x v1.0.0\n";
    let cases = [(own(), ALONE, 0), (own(), requires, 1), (lacking, ALONE, 1)];
    for (listing, gomod, want) in cases {
        let got = diagnosed(&listing, "package a\n", gomod);
        assert_eq!(count(&got, UNTIDIED), want, "{listing} {gomod} {got:?}");
    }
}

/// A file that no editor has open is read again, and its package
/// checked again, when the editor tells that it changed on disk.
#[test]
fn a_file_that_changes_on_disk_is_checked_again() {
    let (root, path) = staged(&own(), "");
    fs::write(root.join("m/a.go"), WRONG).unwrap();
    let folder = format!("{path}/m");
    let (mut session, mut got) = viewed(&root, &folder, AT_ONCE);
    got.extend(heard(&session, &[], (8, 300)));
    assert_eq!(count(&got, COMPILER), 1, "{got:?}");
    fs::write(root.join("m/a.go"), "package a\n").unwrap();
    let told = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":"#,
            r#"{{"changes":[{{"uri":"file://{}/a.go","type":2}}]}}}}"#,
        ),
        folder
    );
    let mut after = heard(&session, &[told], (9, 300));
    listen_for(&session, &mut after, |got| count(got, EMPTIED) > 0);
    assert_eq!(count(&after, COMPILER), 0, "{after:?}");
    assert_eq!(count(&after, EMPTIED), 1, "{after:?}");
    assert_eq!(session.end(true).code, 0);
    fs::remove_dir_all(root).unwrap();
}
