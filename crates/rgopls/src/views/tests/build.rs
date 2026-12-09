//! What no recording holds: a gopls on another system, or with an
//! environment that changes what its `go/build` starts with, and the
//! tables themselves.

use std::env::current_dir;

use protocol::uri_from_path;

use super::super::table::{HOSTS, PORTS};
use super::super::{Build, Folder, GoEnv, ViewType, Workspace, constraint_file, in_dir};
use super::memory::Memory;
use crate::kind::Built;
use crate::settings::Settings;

/// Whether a build on `host`, with the variables `set` in its
/// environment, takes a Go file that asks for `tag` on Linux and
/// `amd64`.
fn takes(host: (&str, &str), set: &[(&str, &str)], tag: &str) -> bool {
    let value = |name: &str| {
        set.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    };
    let build = Build::of(host, value);
    let kept = constraint_file(
        Built::Go,
        format!("//go:build {tag}\n\npackage p\n").as_bytes(),
    );
    build.judge("/w/x.go", &kept).is_for("linux", "amd64")
}

#[test]
fn cgo_is_on_where_the_environment_says_or_the_host_has_it() {
    type Set<'a> = &'a [(&'a str, &'a str)];
    type Case<'a> = ((&'a str, &'a str), Set<'a>, bool);
    let linux = ("linux", "amd64");
    let plan9 = ("plan9", "amd64");
    let cases: [Case<'_>; 12] = [
        (linux, &[], true),
        (linux, &[("CGO_ENABLED", "0")], false),
        (linux, &[("CGO_ENABLED", "yes")], true),
        (linux, &[("CGO_ENABLED", "")], true),
        // A build for another system or processor has no cgo unless asked.
        (linux, &[("GOARCH", "arm64")], false),
        (linux, &[("GOOS", "windows")], false),
        (linux, &[("GOARCH", "arm64"), ("CGO_ENABLED", "1")], true),
        (linux, &[("GOOS", "linux"), ("GOARCH", "amd64")], true),
        // Go has no cgo on Plan 9.
        (plan9, &[], false),
        (plan9, &[("CGO_ENABLED", "1")], true),
        (("nonesuch", "amd64"), &[], false),
        // A variable that is set to nothing is not set.
        (linux, &[("GOOS", ""), ("GOARCH", "")], true),
    ];
    for (host, set, on) in cases {
        assert_eq!(takes(host, set, "cgo"), on, "{host:?} with {set:?}");
    }
    let unset = [("GOOS", ""), ("GOARCH", "")];
    assert!(takes(linux, &unset, "amd64.v1"));
}

#[test]
fn tool_tags_are_those_of_the_system_gopls_is_for() {
    let linux = ("linux", "amd64");
    assert!(takes(
        linux,
        &[],
        "amd64.v1 && goexperiment.dwarf5 && goexperiment.jsonv2"
    ));
    assert!(!takes(linux, &[], "arm64.v8.0"));
    assert!(!takes(linux, &[], "amd64.v2"));
    assert!(takes(
        linux,
        &[("GOARCH", "arm64")],
        "arm64.v8.0 && !amd64.v1"
    ));
    assert!(takes(
        linux,
        &[("GOOS", "darwin")],
        "amd64.v1 && !goexperiment.dwarf5"
    ));
    assert!(takes(
        ("darwin", "arm64"),
        &[],
        "arm64.v8.0 && !goexperiment.dwarf5 && goexperiment.jsonv2"
    ));
    assert!(takes(
        ("windows", "386"),
        &[],
        "386.sse2 && !goexperiment.regabiargs"
    ));
    // A system the table does not know has no tool tags.
    assert!(takes(
        ("nonesuch", "amd64"),
        &[],
        "!amd64.v1 && !goexperiment.jsonv2"
    ));
    assert!(takes(linux, &[("GOOS", "nonesuch")], "!amd64.v1"));
}

#[test]
fn every_build_is_of_gopls_s_release_and_compiler() {
    for host in [
        ("linux", "amd64"),
        ("darwin", "arm64"),
        ("nonesuch", "none"),
    ] {
        assert!(
            takes(host, &[], "go1.27 && !go1.28 && gc && !gccgo"),
            "{host:?}"
        );
    }
}

#[test]
fn a_file_is_judged_by_its_name_alone_and_only_at_a_rooted_path() {
    let build = Build::of(("linux", "amd64"), |_| None);
    let rooted = |path: &str| build.judge(path, b"\npackage p").is_for("linux", "amd64");
    assert!(rooted("/w/x.go"));
    assert!(rooted("/w/linux_windows/../x_linux.go"));
    assert!(!rooted("/w/x_linux.go/../x_windows.go"));
    assert!(!rooted("w/x.go"));
    assert!(!rooted("x.go"));
    assert!(!rooted(""));
}

#[test]
fn this_process_has_a_build() {
    let kept = constraint_file(Built::Go, b"package p\n");
    assert!(
        Build::here()
            .judge("/w/x.go", &kept)
            .is_for("linux", "amd64")
    );
}

#[test]
fn the_tables_list_each_system_once() {
    let hosts: Vec<(&str, &str)> = HOSTS.iter().map(|host| (host.goos, host.goarch)).collect();
    assert!(hosts.is_sorted_by(|a, b| a < b), "{hosts:?}");
    assert!(hosts.len() > 40, "{}", hosts.len());
    let mut ports = PORTS.to_vec();
    ports.sort_unstable();
    ports.dedup();
    assert_eq!(ports.len(), PORTS.len());
    // The ports Go supports first come first, the wider processor
    // before the narrower.
    let first = [
        ("darwin", "amd64"),
        ("darwin", "arm64"),
        ("linux", "amd64"),
        ("linux", "arm64"),
    ];
    assert_eq!(PORTS.get(..4), Some(&first[..]));
}

#[test]
fn a_gowork_that_starts_nowhere_starts_where_the_process_is() {
    let folder = Folder {
        dir: "file:///w".to_owned(),
        settings: Settings::default(),
        env: GoEnv {
            gowork: "some/go.work".to_owned(),
            ..GoEnv::default()
        },
    };
    let (memory, build) = (Memory::default(), Build::of(("linux", "amd64"), |_| None));
    let workspace = Workspace {
        source: &memory,
        build: &build,
        folders: &[&folder],
    };
    let views = workspace.select(&[]);
    let here = current_dir().unwrap();
    let gowork = format!("{}/some/go.work", here.display());
    let [view] = &*views else {
        panic!("{views:?}");
    };
    assert_eq!(
        (view.kind, view.root.as_str()),
        (ViewType::GoWork, "file:///w")
    );
    assert_eq!(view.gowork, uri_from_path(&gowork));
    assert_eq!(
        view.modules,
        Err(format!("stat {gowork}: no such file or directory"))
    );
}

#[test]
fn a_path_is_in_a_directory_by_its_elements() {
    // What Go's `InDir` answers for each directory and path.
    let cases = [
        ("", "", true),
        ("", "x", true),
        ("", "/x", true),
        ("/a", "/a", true),
        ("/a", "/ab", false),
        ("/a", "/a/b", true),
        ("/a/", "/a/b", true),
        ("/a/", "/a/", true),
        ("/a", "/a/", true),
        ("/a/b", "/a", false),
        ("/a/", "/a", false),
        ("/", "/a", true),
        ("/", "/", true),
        ("/a", "/b/a", false),
        ("/a/", "/ab/", false),
        ("src", "/w/src", false),
        ("/a", "", false),
    ];
    for (dir, path, inside) in cases {
        assert_eq!(in_dir(dir, path), inside, "{dir:?} {path:?}");
    }
}
