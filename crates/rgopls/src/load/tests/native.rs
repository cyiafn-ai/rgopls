//! Loads that `golist` answers in place of a `go` command that refuses
//! to list packages, in a module beside a made-up GOROOT.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::time::{Duration, SystemTime};

use crate::gocommand::Surroundings;
use crate::load::{Native, Package, Request, Unsaved, list};
use crate::views::GoEnv;

/// A `go` command that tells the Go environment of a Go 1.27 whose
/// GOROOT is `goroot`, answers the small questions of a load, and
/// refuses to list packages.
fn refusing(goroot: &str, cache: &str) -> String {
    let env = format!(
        r#"{{"GOROOT":"{goroot}","GOVERSION":"go1.27.0","GOOS":"linux","GOARCH":"amd64","GOFLAGS":"","CGO_ENABLED":"0","GOPROXY":"off","GONOPROXY":"","GOPRIVATE":"","GOINSECURE":"","GOPATH":"/gp","GOMODCACHE":"/gp/pkg/mod","GOCACHE":"{cache}"}}"#
    );
    // The variables asked for name GOARCH, so they come first.
    format!(
        "#!/bin/sh\ncase \"$*\" in\nenv*) printf '%s' '{env}' ;;\n*ToolTags*) echo '[amd64.v1]' ;;\n*) echo refused >&2; exit 1 ;;\nesac\n"
    )
}

/// The ID of a package, its Go files and the messages of its errors,
/// with the directory of the module left out of both.
type Natively = (String, Vec<String>, Vec<String>);

/// Writes a GOROOT of the toolchain `version` and a module `m` into
/// `temp`, with files of an hour ago, and a `go` command into `bin`
/// that refuses to list packages.
fn made_up(temp: &std::path::Path, version: &str) -> io::Result<()> {
    let root = temp.to_string_lossy();
    let goroot = format!("{root}/goroot");
    for (path, text) in [
        ("goroot/VERSION", format!("{version}\ntime x\n")),
        ("goroot/src/unsafe/unsafe.go", "package unsafe\n".to_owned()),
        (
            "goroot/src/builtin/builtin.go",
            "package builtin\n".to_owned(),
        ),
        ("m/go.mod", "module m\n\ngo 1.27\n".to_owned()),
        ("m/m.go", "package m\n".to_owned()),
        ("m/m_test.go", "package m\n".to_owned()),
        ("m/cmd/main.go", "package main\n".to_owned()),
    ] {
        let path = temp.join(path);
        let parent = path.parent().unwrap_or(temp);
        fs::create_dir_all(parent)?;
        fs::write(&path, text)?;
        // Files of an hour ago leave their directories to the index of
        // the `go` command, unless the editor holds a text there.
        let old = SystemTime::now() - Duration::from_secs(3600);
        let file = fs::File::options().write(true).open(&path)?;
        file.set_modified(old)?;
    }
    fs::create_dir_all(temp.join("bin"))?;
    recorded::program(&temp.join("bin/go"), &refusing(&goroot, "/cache"))?;
    Ok(())
}

/// The IDs and files of the packages that a load of `./...` in the
/// module `m` lists, with a `go` command that refuses to list them,
/// when the toolchain of GOROOT says it is `version` and the editor has
/// the texts `unsaved` for files of `m`, named from there.
fn listed_natively(version: &str, unsaved: &[(&str, &str)]) -> Result<Vec<Natively>, String> {
    let said = |error: io::Error| error.to_string();
    let temp = recorded::scratch("native").map_err(said)?;
    let root = temp.to_string_lossy().into_owned();
    let goroot = format!("{root}/goroot");
    made_up(&temp, version).map_err(said)?;
    let path = (OsString::from("PATH"), temp.join("bin").into_os_string());
    let host = Surroundings::new([path]);
    let dir = format!("{root}/m");
    let env = GoEnv {
        goroot,
        ..GoEnv::default()
    };
    let native = Native::probe(&host, &dir, &[], &env);
    let paths: Vec<String> = unsaved
        .iter()
        .map(|(name, _)| format!("{dir}/{name}"))
        .collect();
    let unsaved: Vec<Unsaved<'_>> = paths
        .iter()
        .zip(unsaved)
        .map(|(path, (_, text))| (path.as_str(), text.as_bytes()))
        .collect();
    let loaded = list(&Request {
        host: &host,
        dir: &dir,
        env: &[],
        build_flags: &[],
        query: &["./...".to_owned()],
        unsaved: &unsaved,
        tell: None,
        now: SystemTime::now,
        native: native.as_ref(),
    });
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(&temp);
    let short = |file: &String| file.strip_prefix(&dir).unwrap_or(file).to_owned();
    // The test program imports packages that this GOROOT lacks.
    let packages = loaded?.packages.into_iter();
    let own = |package: &Package| package.id.starts_with('m');
    Ok(packages
        .filter(own)
        .map(|package| {
            let problems = package
                .errors
                .iter()
                .map(|problem| problem.msg.replace(&dir, ""));
            let files = package.go_files.iter().map(short).collect();
            (package.id, files, problems.collect())
        })
        .collect())
}

#[test]
fn golist_lists_the_packages_of_a_go_1_27_in_place_of_the_go_command() {
    let files = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let mut listed = listed_natively("go1.27.0", &[]).unwrap();
    listed.sort();
    // The test program's file is in GOCACHE, as the command's is.
    assert_eq!(
        listed,
        vec![
            ("m".to_owned(), files(&["/m.go"]), vec![]),
            (
                "m [m.test]".to_owned(),
                files(&["/m.go", "/m_test.go"]),
                vec![]
            ),
            ("m.test".to_owned(), files(&["/cache/testmain.go"]), vec![]),
            ("m/cmd".to_owned(), files(&["/cmd/main.go"]), vec![]),
        ]
    );
    // Any other toolchain is left to the command.
    let refused = "err: exit status 1: stderr: refused\n";
    assert_eq!(listed_natively("go1.26.3", &[]), Err(refused.to_owned()));
}

#[test]
fn golist_reads_the_unsaved_texts_of_go_files() {
    let files = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    // A file that only the editor has, the one Go file of `cmd` left
    // out by a build constraint, which leaves no package there, and a
    // test with cgo. The `go` command reads a directory with such a
    // text as `go/build` does, which names the test by its path.
    let unsaved = [
        ("cmd/main.go", "//go:build ignore\n\npackage main\n"),
        ("m_test.go", "package m\n\nimport \"C\"\n"),
        ("n.go", "package m\n"),
    ];
    let mut listed = listed_natively("go1.27.0", &unsaved).unwrap();
    listed.retain(|(id, _, _)| !id.contains("test"));
    let cgo = "use of cgo in test /m_test.go not supported".to_owned();
    assert_eq!(
        listed,
        vec![("m".to_owned(), files(&["/m.go", "/n.go"]), vec![cgo])]
    );
    // The text of any other file is left to the command.
    let refused = "err: exit status 1: stderr: refused\n";
    let gomod = [("go.mod", "module m\n")];
    assert_eq!(listed_natively("go1.27.0", &gomod), Err(refused.to_owned()));
}
