//! The table of GODEBUG settings against Go's own, and what the records
//! cannot show: a toolchain whose settings the table does not know, and
//! the directory of a record behind a space.

use recorded::compare_within;

use super::edges::memory;
use super::workspace::listed_by;
use super::{LIMIT, Memory, limited};
use crate::godebug::{KNOWN, REMOVED, check, replace_prefix};
use crate::{NeedsGo, WorkFile};

/// What the `go` command of Go 1.27 says of each setting of its table
/// with a few values, and of a few settings beside them, as a `godebug`
/// line of `go.mod`: `ok` or its complaint.
const SETTINGS: &[u8] = include_bytes!("testdata/godebugs.tsv");

/// A module with one Go file that starts with `line`, and with `more`
/// at the end of its `go.mod`.
fn module(more: &str, line: &str) -> Memory {
    let mut files = memory("/r", format!("-- a.go --\n{line}package a\n").as_bytes());
    let go_mod = format!("-- go.mod --\nmodule example.com/m\n\ngo 1.27\n{more}");
    files.add("/r/m", go_mod.as_bytes(), true);
    files
}

#[test]
fn the_table_judges_every_setting_as_go_does() {
    let judged = |setting: &[u8]| {
        let (key, value) = str::from_utf8(setting).unwrap().split_once('=').unwrap();
        check("godebug", key, value, "1.27.0").map_or_else(|words| words, |()| "ok".into())
    };
    assert_eq!(compare_within(LIMIT, SETTINGS, judged), Ok(309));
}

#[test]
fn every_setting_of_the_table_is_one_of_go() {
    let recorded = str::from_utf8(SETTINGS).unwrap();
    assert!(KNOWN.is_sorted());
    let gone = REMOVED.iter().map(|gone| gone.name);
    for name in KNOWN.into_iter().chain(gone) {
        assert!(recorded.contains(&format!("\"{name}=0\"\t")), "{name}");
    }
}

#[test]
fn a_directory_is_replaced_where_go_replaces_it() {
    // Go's `replacePrefix` knows no paths: it replaces at the start,
    // after a space, after a line break and after a tab that follows
    // one, and nowhere else. A record cannot put the directory it is
    // made in behind a space.
    let said = "/r/m/a.go:1: x /r/m/b.go \"/r/m\" x//r/m\n/r/m/c.go:2\n\t/r/m/d.go:3 \t/r/m\n";
    let short = "./a.go:1: x ./b.go \"/r/m\" x//r/m\n./c.go:2\n\t./d.go:3 \t/r/m\n";
    assert_eq!(replace_prefix(said, "/r/m", "."), short);
    assert_eq!(replace_prefix(said, "/r/n", "."), said);
}

#[test]
fn the_lines_of_another_toolchain_are_left_to_the_go_command() {
    limited(|| {
        let list = |files: &Memory, version: &str| {
            listed_by(files, version, "/r/m", WorkFile::Auto).map(|listing| listing.json())
        };
        let in_go_mod = module("\ngodebug panicnil=1\n", "");
        let in_file = module("", "//go:debug panicnil=1\n");
        let mut in_go_work = module("", "");
        let go_work = "-- go.work --\ngo 1.27\n\nuse ./m\n\ngodebug panicnil=1\n";
        in_go_work.add("/r", go_work.as_bytes(), true);
        for files in [&in_go_mod, &in_file, &in_go_work] {
            assert_eq!(list(files, "1.27.3"), list(&module("", ""), "1.27.3"));
        }
        let refused = |files: &Memory| list(files, "1.28.0").unwrap_err();
        assert_eq!(refused(&in_go_mod), NeedsGo::Directive("godebug"));
        assert_eq!(refused(&in_file), NeedsGo::GoDebug("example.com/m".into()));
        assert_eq!(refused(&in_go_work), NeedsGo::WorkDirective("godebug"));
        // A line that Go 1.27 refuses may be one that another Go takes.
        let wrong = module("\ngodebug nosuch=1\n", "");
        assert_eq!(refused(&wrong), NeedsGo::Directive("godebug"));
        let mut wrong = module("", "");
        wrong.add("/r", go_work.replace("panicnil", "nosuch").as_bytes(), true);
        assert_eq!(refused(&wrong), NeedsGo::WorkDirective("godebug"));
        assert_eq!(
            list(&module("", ""), "1.28.0"),
            list(&module("", ""), "1.27.3")
        );
    });
}
