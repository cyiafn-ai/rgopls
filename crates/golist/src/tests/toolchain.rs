//! What GOTOOLCHAIN changes: the records are made with `local`, and a
//! `go` command that may switch runs another Go where a file asks.

use super::edges::{build, memory};
use super::limited;
use crate::{ModuleMode, NeedsGo, Proxy, Request, Toolchain, WorkFile, list};

/// How many packages `.` lists in the module `module` under `/r/m`,
/// with the `go.work` file `work` in `/r` where there is one, for a
/// `go` command that may switch toolchains where `switches` is set.
fn listed(module: &str, work: Option<&str>, switches: bool) -> Result<usize, NeedsGo> {
    let mut files = memory("/r", module.as_bytes());
    if let Some(work) = work {
        files.add("/r", work.as_bytes(), true);
    }
    let context = build("linux", "amd64", false);
    let request = Request {
        toolchain: Toolchain {
            goroot: "/r/goroot",
            version: "1.27.0",
            switches,
        },
        context: &context,
        modules: ModuleMode::On,
        work: WorkFile::Auto,
        gopath: &[],
        module_cache: "/r/mc",
        proxy: Proxy::Servers,
        dir: "/r/m",
        patterns: &["."],
        tests: false,
    };
    list(&files, &request).map(|listing| listing.packages.len())
}

/// A module for Go 1.27 with the lines `lines` in its `go.mod` file.
fn module(lines: &str) -> String {
    format!("-- go.mod --\nmodule example.com/m\n\ngo 1.27\n{lines}\n-- a.go --\npackage a\n")
}

/// A `go.work` file for Go 1.27 with the lines `lines`.
fn work(lines: &str) -> String {
    format!("-- go.work --\ngo 1.27\n{lines}\nuse ./m\n")
}

/// The number of packages that `listed` gives for `lines` in `go.mod`
/// and, for a plain module, in `go.work`.
fn both(lines: &str, switches: bool) -> [Result<usize, NeedsGo>; 2] {
    [
        listed(&module(lines), None, switches),
        listed(&module(""), Some(&work(lines)), switches),
    ]
}

#[test]
fn a_go_command_that_may_not_switch_passes_over_a_toolchain_line() {
    limited(|| {
        for lines in [
            "toolchain go1.28.0",
            "toolchain go1.27.0 // why",
            "toolchain go1.21.0",
        ] {
            assert_eq!(both(lines, false), [Ok(1), Ok(1)], "{lines}");
        }
    });
}

#[test]
fn a_go_command_that_may_switch_leaves_a_newer_toolchain_to_go() {
    limited(|| {
        for lines in ["toolchain go1.28.0", "  toolchain\tgo1.27.4-x"] {
            let newer = Err(NeedsGo::NewerGo);
            assert_eq!(both(lines, true), [newer.clone(), newer], "{lines}");
        }
        for lines in ["toolchain go1.27.0", "toolchain go1.21.0"] {
            assert_eq!(both(lines, true), [Ok(1), Ok(1)], "{lines}");
        }
    });
}

#[test]
fn the_default_toolchain_switches_nothing() {
    limited(|| {
        // go.mod may not keep the line, go.work may.
        for switches in [false, true] {
            let listed = both("toolchain default", switches);
            assert_eq!(listed, [Err(NeedsGo::Stops), Ok(1)]);
        }
    });
}

#[test]
fn a_toolchain_line_that_names_no_go_stops_a_go_command_that_may_switch() {
    limited(|| {
        // It stops before it parses the file; with `local` the parser stops
        // over the line. Another word is no toolchain line.
        let refused = listed(&module("toolchain x"), None, true);
        assert_eq!(refused, Err(NeedsGo::Directive("toolchain")));
        for (lines, switches) in [("toolchain x", false), ("toolchainx go1.28.0", true)] {
            let refused = listed(&module(lines), None, switches);
            assert!(matches!(refused, Err(NeedsGo::GoMod(_))), "{refused:?}");
        }
    });
}

#[test]
fn a_go_line_of_go_work_for_a_newer_go_switches_a_go_command_that_may() {
    limited(|| {
        let newer = "-- go.work --\ngo 1.28\nuse ./m\n";
        let module = module("");
        assert_eq!(listed(&module, Some(newer), false), Err(NeedsGo::WorkStops));
        assert_eq!(listed(&module, Some(newer), true), Err(NeedsGo::NewerGo));
    });
}
