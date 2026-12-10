//! The load against shell scripts that stand in for the `go` command,
//! and the reading of a run of `go list` on runs made up here.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::invoke::listed;
use super::overlay::Overlaid;
use super::roots::Roots;
use super::{FIELDS, Loaded, Request, Unsaved, list};
use crate::gocommand::{Failure, Ran, Surroundings};

/// A `go` command that answers the three questions of a load with
/// what the shell commands `tags`, `sizes` and `packages` print.
fn script(tags: &str, sizes: &str, packages: &str) -> String {
    format!(
        "#!/bin/sh\ncase \"$*\" in\n*ReleaseTags*) {tags} ;;\n*GOARCH*) {sizes} ;;\n*) {packages} ;;\nesac\n"
    )
}

/// The tags of a Go 1.27 and the sizes of its compiler on `amd64`.
const TAGS: &str = "printf '[go1.1 go1.27]\\n'";
const SIZES: &str = "printf 'amd64 gc\\n'";

/// The name of the first package a load lists, or nothing when it
/// lists none, or why it failed.
type Listed = Result<String, String>;

/// A shell command that lists one package with `name` as its name.
fn named(name: &str) -> String {
    format!(r#"printf '{{"ImportPath":"x","Name":"%s"}}' {name}"#)
}

/// What a load of `./` and `builtin` comes to with the `go` command
/// `script`, the build flags `flags` and the variable `EXTRA` set for
/// the commands, and what the commands were told of.
fn loaded(script: &str, flags: &[&str]) -> (Listed, Vec<String>) {
    let bin = recorded::scratch("load").unwrap();
    recorded::program(&bin.join("go"), script).unwrap();
    let path = (OsString::from("PATH"), bin.clone().into_os_string());
    let host = Surroundings::new([path, ("GOPATH".into(), "/gp".into())]);
    let told = Mutex::new(Vec::new());
    let tell = |text: &str| told.lock().unwrap().push(text.to_owned());
    let flags: Vec<String> = flags.iter().map(|&flag| flag.to_owned()).collect();
    let request = Request {
        host: &host,
        dir: "/tmp",
        env: &[("EXTRA", "set"), ("GO111MODULE", "auto")],
        build_flags: &flags,
        query: &["./".to_owned(), "builtin".to_owned()],
        unsaved: &[],
        tell: Some(&tell),
        now: || UNIX_EPOCH + Duration::from_secs(5),
        native: None,
    };
    let first = |loaded: Loaded| loaded.packages.first().map(|package| package.name.clone());
    let listed = list(&request).map(|loaded| first(loaded).unwrap_or_default());
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(bin);
    (listed, told.into_inner().unwrap())
}

#[test]
fn a_load_asks_for_the_packages_as_gopls_does() {
    // The command names its package by what it was started with.
    let echo = named(r#""$PWD|$*|$GO111MODULE|$EXTRA""#);
    let (listed, told) = loaded(&script(TAGS, SIZES, &echo), &["-tags=x", "-mod=mod"]);
    let flags = "-compiled=true -test=true -export=false -deps=true -find=false -buildvcs=false";
    // The build flags come twice: the runner puts them first, and the
    // list of arguments has them again.
    assert_eq!(
        listed,
        Ok(format!(
            "/tmp|list -tags=x -mod=mod -e {FIELDS} {flags} -pgo=off -tags=x -mod=mod -- ./ builtin|auto|set"
        ))
    );
    // Each command is told of twice, with the variables it finds.
    let env = "GOROOT= GOPATH=/gp GO111MODULE=auto GOPROXY= PWD=/tmp";
    let sizes =
        r#"go list -tags=x -mod=mod -f "{{context.GOARCH}} {{context.Compiler}}" -- unsafe"#;
    for line in [
        format!("starting {env} {sizes}"),
        format!("0s for {env} {sizes}"),
        "starting GOROOT= GOPATH=/gp GO111MODULE=off GOPROXY= PWD=/tmp go list -e -f {{context.ReleaseTags}} -- unsafe".to_owned(),
    ] {
        assert!(told.contains(&line), "{line}\n{told:?}");
    }
    assert_eq!(told.len(), 6, "{told:?}");
}

#[test]
fn an_older_go_command_is_asked_in_its_words() {
    let echo = named(r#""$*""#);
    let flags = "-compiled=true -test=true -export=false -deps=true -find=false -buildvcs=false";
    let cases = [
        ("[go1.18]", format!("list -e -json {flags} -- ./ builtin")),
        (
            "[go1.19]",
            format!("list -e {FIELDS} {flags} -- ./ builtin"),
        ),
        (
            "[go1.20]",
            format!("list -e {FIELDS} {flags} -- ./ builtin"),
        ),
        (
            "[go1.21]",
            format!("list -e {FIELDS} {flags} -pgo=off -- ./ builtin"),
        ),
    ];
    for (tags, wanted) in cases {
        let tags = format!("printf '{tags}\\n'");
        let (listed, _) = loaded(&script(&tags, SIZES, &echo), &[]);
        assert_eq!(listed, Ok(wanted), "{tags}");
    }
}

#[test]
fn the_first_failure_of_a_load_is_its_error_and_the_sizes_come_first() {
    let fails = "echo broken >&2; exit 3";
    let broken = "err: exit status 3: stderr: broken\n".to_owned();
    let nothing = "true";
    let parse = "could not parse GOARCH and Go compiler in format \"<GOARCH> <compiler>\":\n\
                 stdout: <<amd64\n>>\nstderr: <<warned\n>>";
    let cases = [
        (script(TAGS, SIZES, nothing), Ok(String::new())),
        (script(TAGS, SIZES, fails), Err(broken.clone())),
        (script(fails, SIZES, nothing), Err(broken.clone())),
        (
            script("echo '[a b]'", SIZES, nothing),
            Err("no parseable ReleaseTags in [a b]".to_owned()),
        ),
        // The sizes decide, whatever the other commands said.
        (script(TAGS, fails, "exit 9"), Err(broken.clone())),
        (script("exit 9", fails, nothing), Err(broken)),
        (
            script(TAGS, "echo amd64; echo warned >&2", nothing),
            Err(parse.to_owned()),
        ),
        (
            script(TAGS, "echo amd64 tinygo", nothing),
            Err(r#"can't determine type sizes for compiler "tinygo" on GOARCH "amd64""#.to_owned()),
        ),
        (
            script(TAGS, "echo sparc gc", "exit 9"),
            Err("err: exit status 9: stderr: ".to_owned()),
        ),
        // Only the first two words of the sizes count.
        (
            script(TAGS, "echo ' wasm\tgccgo x'", &named("listed")),
            Ok("listed".to_owned()),
        ),
    ];
    for (script, wanted) in cases {
        assert_eq!(loaded(&script, &[]).0, wanted, "{script}");
    }
}

/// A load of `query` in `/tmp` on `host`, with nothing else set.
fn plain(host: &Surroundings, query: &[String]) -> Result<Loaded, String> {
    list(&Request {
        host,
        dir: "/tmp",
        env: &[],
        build_flags: &[],
        query,
        unsaved: &[],
        tell: None,
        now: SystemTime::now,
        native: None,
    })
}

#[test]
fn a_load_without_a_go_command_says_so() {
    let host = Surroundings::new([(OsString::from("PATH"), OsString::from("/nowhere"))]);
    let missing = r#"exec: "go": executable file not found in $PATH"#;
    assert_eq!(
        plain(&host, &[]).map(|loaded| loaded.packages),
        Err(format!(
            "err: go command required, not found: {missing}: stderr: "
        ))
    );
}

/// What a load of `./...` in `/tmp` comes to for a server that runs
/// in `/srv`, with a `go` command that prints `env` for the Go
/// environment and `packages` for the packages.
fn listed_from(env: &str, packages: &str) -> Result<Loaded, String> {
    let said = |error: io::Error| error.to_string();
    let bin = recorded::scratch("load").map_err(said)?;
    let answers = format!(
        "case \"$1\" in\nenv) printf '%s' '{env}' ;;\n*) printf '%s' '{packages}' ;;\nesac"
    );
    recorded::program(&bin.join("go"), &script(TAGS, SIZES, &answers)).map_err(said)?;
    let path = (OsString::from("PATH"), bin.clone().into_os_string());
    let host = Surroundings::new([path]).within("/srv".into());
    let loaded = plain(&host, &["./...".to_owned()]);
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(bin);
    loaded
}

#[test]
fn a_gopath_that_is_not_absolute_starts_where_the_server_runs() {
    // Go's `filepath.Abs` starts at the working directory of the
    // process, not at the directory of the load.
    let env = r#"{"GOMOD":"","GOPATH":"rel"}"#;
    let ids = |dir: &str| {
        let absent = format!(r#"{{"ImportPath":"{dir}","Error":{{"Err":"no Go files"}}}}"#);
        let loaded = listed_from(env, &absent).unwrap();
        let ids = loaded.packages.into_iter().map(|package| package.id);
        ids.collect::<Vec<String>>()
    };
    assert_eq!(ids("/srv/rel/src/k"), ["k"]);
    assert_eq!(ids("/tmp/rel/src/k"), ["/tmp/rel/src/k"]);
}

#[test]
fn an_empty_gopath_has_no_directory() {
    // Go's `filepath.SplitList` makes no directory of nothing.
    let as_it_is = |dir: &str| Ok(dir.to_owned());
    assert_eq!(Roots::of_gopath("", &as_it_is), Ok(Roots::default()));
}

#[test]
fn a_directory_that_is_not_absolute_is_the_error_of_the_load() {
    // go/packages ends the process there.
    let listed = listed_from("{}", r#"{"ImportPath":"x","Dir":"rel"}"#);
    assert_eq!(
        listed.map(|loaded| loaded.packages),
        Err("internal error: go list returned non-absolute Package.Dir: rel".to_owned())
    );
}

#[test]
fn an_error_of_a_dependency_that_is_null_is_left_out() {
    // gopls dies of such a list.
    let packages = r#"{"ImportPath":"x","DepsErrors":[null,{"Err":"e"}]}"#;
    let listed = listed_from("{}", packages).unwrap();
    let errors = listed.packages[0].deps_errors.iter();
    assert_eq!(errors.map(|error| &*error.err).collect::<Vec<_>>(), ["e"]);
}

/// A run of `go list` that ended with the exit code 1 after it wrote
/// `out` and `err`.
fn ended(out: &str, err: &str) -> Ran {
    Ran {
        out: out.into(),
        err: err.into(),
        failure: Some(Failure::Ended("exit status 1".into())),
    }
}

/// The package `invokeGo` makes up for the error `err` of the package
/// at `path`.
fn made_up(path: &str, err: &str) -> String {
    format!(
        r#"{{"ImportPath": "{path}","Incomplete": true,"Error": {{"Pos": "","Err": "{err}"}}}}"#
    )
}

/// What is read from a run that wrote `out` and `err` and failed.
fn read(out: &str, err: &str) -> Result<String, String> {
    listed(ended(out, err), false).map(|out| String::from_utf8(out).unwrap())
}

#[test]
fn a_run_that_did_not_end_by_itself_is_an_error() {
    let run = |failure| Ran {
        out: b"out".to_vec(),
        err: b"err".to_vec(),
        failure,
    };
    assert_eq!(listed(run(None), false), Ok(b"out".to_vec()));
    assert_eq!(
        listed(run(Some(Failure::Missing)), false),
        Err("'go list' driver requires 'go', but executable file not found in $PATH".to_owned())
    );
    assert_eq!(
        listed(
            run(Some(Failure::Unstarted(
                "chdir /x: no such file or directory".into()
            ))),
            false
        ),
        Err("couldn't run 'go': chdir /x: no such file or directory".to_owned())
    );
    assert_eq!(
        listed(run(Some(Failure::GivenUp)), false),
        Err("couldn't run 'go': context canceled".to_owned())
    );
}

#[test]
fn a_failed_list_is_read_as_go_packages_reads_it() {
    let friendly = |err: &str| Err(format!("err: exit status 1: stderr: {err}"));
    let arguments = "command-line-arguments";
    let cases = [
        ("", "boom\n", friendly("boom\n")),
        ("{}", "", friendly("")),
        (
            "{}",
            "flag provided but not defined: -pgo\nusage\n",
            Err("unsupported version of go: exit status 1: flag provided but not defined: -pgo\nusage\n".to_owned()),
        ),
        // These two win over what comes below.
        (
            "{}",
            "go: unexpected directory layout: named files must be .go files\n",
            friendly("go: unexpected directory layout: named files must be .go files\n"),
        ),
        (
            "{}",
            "# example.com/p\ngo: no such tool \"compile\"\n",
            friendly("# example.com/p\ngo: no such tool \"compile\"\n"),
        ),
        // An error of the C compiler under the name of its package,
        // and one of pkg-config: the packages are listed.
        ("{}", "# example.com/p\ncgo failed\n", Ok("{}".to_owned())),
        ("{}", "# \u{e9}t\u{e9}/p_1\n", Ok("{}".to_owned())),
        ("{}", "# pkg-config --cflags x\nnot found\n", Ok("{}".to_owned())),
        ("{}", "# a b\n", friendly("# a b\n")),
        ("{}", "# a:b\n", friendly("# a:b\n")),
        ("{}", "x # a\n", friendly("x # a\n")),
        ("{}", "\nnamed files must be .go files: x\n\n", Ok(made_up(arguments, "named files must be .go files: x"))),
        ("{}", "named files must all be in one directory; have a and b\n", Ok(made_up(arguments, "named files must all be in one directory; have a and b"))),
        ("{}", "stat: no such directory  /a/b \nmore\n", Ok(made_up("/a/b \\nmore", r"stat: no such directory  /a/b \nmore"))),
        ("{}", "open x: no such file or directory\n", Ok(made_up(arguments, "open x: no such file or directory"))),
        ("{}", "The system cannot find the file specified.", Ok(made_up(arguments, "The system cannot find the file specified."))),
        ("{}", "The system cannot find the path specified.", Ok(made_up(arguments, "The system cannot find the path specified."))),
        ("{}", "directory x outside available modules", Ok(made_up(arguments, "directory x outside available modules"))),
        ("{}", "directory x outside module root", Ok(made_up(arguments, "directory x outside module root"))),
        ("{}", "go build a/b: no Go files in /d\n", Ok("{}".to_owned())),
        ("", "go build a/b: no Go files in /d\n", Ok(made_up("a/b", "go build a/b: no Go files in /d"))),
        ("", "a/b: no Go files in /d\n", Ok(made_up("", "a/b: no Go files in /d"))),
        ("", "go build no Go files in /d\n", Ok(made_up("", "go build no Go files in /d"))),
    ];
    for (out, err, wanted) in cases {
        assert_eq!(read(out, err), wanted, "{err}");
    }
}

#[test]
fn a_failed_list_of_a_go_file_is_an_answer() {
    assert_eq!(listed(ended("{}", "boom"), true), Ok(b"{}".to_vec()));
    // Any argument that ends like a Go file counts, also a flag.
    let fails = format!("{}; exit 1", named("listed"));
    let (listed, _) = loaded(&script(TAGS, SIZES, &fails), &["-tags=a.go"]);
    assert_eq!(listed, Ok("listed".to_owned()));
}

#[test]
fn two_texts_of_one_name_are_two_files_that_go_with_the_load() {
    let temp = recorded::scratch("overlay").unwrap();
    let host = Surroundings::new([("TMPDIR".into(), temp.clone().into_os_string())]);
    let unsaved: [Unsaved<'_>; 2] = [("/a/x.go", b"one"), ("/b/x.go", b"two")];
    let made = Overlaid::write(&host, &unsaved).unwrap().unwrap();
    let list = made.flag().strip_prefix("-overlay=").unwrap().to_owned();
    assert!(list.starts_with(&*temp.to_string_lossy()), "{list}");
    let json = fs::read_to_string(&list).unwrap();
    // The text that stands in for the file at `path`.
    let text_for = |path: &str| {
        let (_, rest) = json.split_once(&format!("\"{path}\":\"")).unwrap();
        let (file, _) = rest.split_once('"').unwrap();
        fs::read(file).unwrap()
    };
    assert_eq!(text_for("/a/x.go"), b"one");
    assert_eq!(text_for("/b/x.go"), b"two");
    drop(made);
    assert!(fs::read_dir(&temp).unwrap().next().is_none());
    assert_eq!(
        Overlaid::write(&host, &[]).map(|made| made.is_none()),
        Ok(true)
    );
    let _removed = fs::remove_dir_all(temp);
}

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

/// The ID of a package and its Go files, below the module where they
/// are in it.
type Natively = (String, Vec<String>);

/// The IDs and files of the packages that a load of `./...` in the
/// module `m` lists, with a `go` command that refuses to list them,
/// when the toolchain of GOROOT says it is `version`.
fn listed_natively(version: &str) -> Result<Vec<Natively>, String> {
    let said = |error: io::Error| error.to_string();
    let temp = recorded::scratch("native").map_err(said)?;
    let root = temp.to_string_lossy().into_owned();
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
        let parent = path.parent().unwrap_or(&temp);
        fs::create_dir_all(parent).map_err(said)?;
        fs::write(path, text).map_err(said)?;
    }
    fs::create_dir_all(temp.join("bin")).map_err(said)?;
    recorded::program(&temp.join("bin/go"), &refusing(&goroot, "/cache")).map_err(said)?;
    let path = (OsString::from("PATH"), temp.join("bin").into_os_string());
    let host = Surroundings::new([path]);
    let dir = format!("{root}/m");
    let env = crate::views::GoEnv {
        goroot,
        ..crate::views::GoEnv::default()
    };
    let native = super::Native::probe(&host, &dir, &[], &env);
    let loaded = list(&Request {
        host: &host,
        dir: &dir,
        env: &[],
        build_flags: &[],
        query: &["./...".to_owned()],
        unsaved: &[],
        tell: None,
        now: SystemTime::now,
        native: native.as_ref(),
    });
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(&temp);
    let short = |file: &String| file.strip_prefix(&dir).unwrap_or(file).to_owned();
    // The test program imports packages that this GOROOT lacks.
    let packages = loaded?.packages.into_iter();
    let own = |package: &super::Package| package.id.starts_with('m');
    Ok(packages
        .filter(own)
        .map(|package| (package.id, package.go_files.iter().map(short).collect()))
        .collect())
}

#[test]
fn golist_lists_the_packages_of_a_go_1_27_in_place_of_the_go_command() {
    let files = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let mut listed = listed_natively("go1.27.0").unwrap();
    listed.sort();
    // The test program's file is in GOCACHE, as the command's is.
    assert_eq!(
        listed,
        vec![
            ("m".to_owned(), files(&["/m.go"])),
            ("m [m.test]".to_owned(), files(&["/m.go", "/m_test.go"])),
            ("m.test".to_owned(), files(&["/cache/testmain.go"])),
            ("m/cmd".to_owned(), files(&["/cmd/main.go"])),
        ]
    );
    // Any other toolchain is left to the command.
    let refused = "err: exit status 1: stderr: refused\n";
    assert_eq!(listed_natively("go1.26.3"), Err(refused.to_owned()));
}
