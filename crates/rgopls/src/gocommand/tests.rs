//! The runner against stand-ins for the `go` command: shell scripts in
//! a directory made for the test, which is the `PATH`.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::{env, fs};

use json::Value;

use super::{Found, Invocation, Surroundings, ending, fetch, look};
use crate::settings::Settings;

/// A stand-in that answers the three questions of `fetch` like a Go
/// 1.27 on Linux, and tells with each answer what it was started with.
const ANSWERS: &str = r#"#!/bin/sh
case "$1" in
env) printf '{"GOOS":"linux","GOARCH":"amd64","GOCACHE":"/c","GOMODCACHE":"/m","GOPATH":"/gp","GOPRIVATE":"p","GOFLAGS":"-mod=mod","GO111MODULE":"on","GOTOOLCHAIN":"local","GOROOT":"%s"}\n' "$PWD|$*|${GO111MODULE-unset}|${EXTRA-unset}" ;;
list) printf '[go1.1 go1.26 go1.27 %s]\n' "$PWD|$*|${GO111MODULE-unset}|${EXTRA-unset}" ;;
version) printf 'go version go1.27.0 linux/amd64 %s\n' "$PWD|$*|${GO111MODULE-unset}|${EXTRA-unset}" ;;
esac
"#;

/// A directory with a program `go` whose text is `script`, and the
/// surroundings whose `PATH` is that directory alone, with the
/// variables `more` too.
fn stand_in(script: &str, more: &[(&str, &str)]) -> (PathBuf, Surroundings) {
    let bin = recorded::scratch("gocommand").unwrap();
    let program = bin.join("go");
    recorded::program(&program, script).unwrap();
    let path = (OsString::from("PATH"), bin.clone().into_os_string());
    let more = more
        .iter()
        .map(|&(name, value)| (name.into(), value.into()));
    (bin, Surroundings::new(std::iter::once(path).chain(more)))
}

/// What `go env` answers to a server with the stand-in `script`, in the
/// directory `dir`, or why there is no answer.
fn asked(script: &str, dir: &str) -> Result<String, String> {
    let (bin, host) = stand_in(script, &[]);
    let invocation = Invocation {
        verb: "env",
        args: &["-json"],
        env: &[],
        dir,
    };
    let answer = host.go(&invocation, &|| false);
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(bin);
    answer.map(|out| String::from_utf8_lossy(&out).into_owned())
}

#[test]
fn the_three_answers_make_the_environment_of_a_folder() {
    let (bin, host) = stand_in(ANSWERS, &[("GOWORK", "/w/go.work"), ("EXTRA", "host")]);
    let mut settings = Settings::default();
    let wishes = r#"{"env":{"EXTRA":"set","GO111MODULE":"auto"}}"#;
    assert_eq!(settings.set(&json::parse(wishes.as_bytes()).unwrap()), None);
    let env = fetch(&host, "/tmp", &settings, &|| false).unwrap();
    assert_eq!(
        [&env.goos, &env.goarch, &env.gocache, &env.gomodcache],
        ["linux", "amd64", "/c", "/m"]
    );
    assert_eq!(
        [&env.gopath, &env.goprivate, &env.goflags, &env.go111module],
        ["/gp", "p", "-mod=mod", "on"]
    );
    assert_eq!(env.gotoolchain, "local");
    // Each command runs in the folder, with the variables of the
    // setting over those of the server. Only the one for the release
    // tags has modules off.
    let names =
        "GO111MODULE GOARCH GOCACHE GOFLAGS GOMODCACHE GOOS GOPATH GOPRIVATE GOROOT GOTOOLCHAIN";
    assert_eq!(env.goroot, format!("/tmp|env -json {names}|auto|set"));
    assert_eq!(env.go_version, 27);
    assert_eq!(
        env.go_version_output,
        "go version go1.27.0 linux/amd64 /tmp|version|auto|set\n"
    );
    assert_eq!(env.gowork, "/w/go.work");
    assert_eq!(env.driver, "");
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn the_release_tags_are_asked_for_with_modules_off() {
    let script = ANSWERS.replace("go1.1 go1.26 go1.27 %s", "%s");
    let (bin, host) = stand_in(&script, &[]);
    let error = fetch(&host, "/tmp", &Settings::default(), &|| false).unwrap_err();
    // No tag has a number, so the error lists them, and with them what
    // the command was started with.
    let asked = "list -e -f {{context.ReleaseTags}} -- unsafe";
    assert_eq!(
        error,
        format!("no parseable ReleaseTags in [/tmp|{asked}|off|unset]")
    );
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn a_command_that_fails_is_told_in_the_words_of_gopls() {
    let failing = "#!/bin/sh\necho out\necho 'go: broken' >&2\nexit 3\n";
    assert_eq!(
        asked(failing, "/tmp"),
        Err("err: exit status 3: stderr: go: broken\n".to_owned())
    );
    let killed = "#!/bin/sh\necho dying >&2\nkill -9 $$\n";
    assert_eq!(
        asked(killed, "/tmp"),
        Err("err: signal: killed: stderr: dying\n".to_owned())
    );
    let ended = "#!/bin/sh\nkill -15 $$\n";
    assert_eq!(
        asked(ended, "/tmp"),
        Err("err: signal: terminated: stderr: ".to_owned())
    );
    assert_eq!(
        asked("#!/bin/sh\necho '{}'\necho warned >&2\n", "/tmp"),
        Ok("{}\n".to_owned())
    );
}

#[test]
fn a_command_that_does_not_start_is_told_in_the_words_of_go() {
    assert_eq!(
        asked("#!/bin/sh\n", "/nonesuch/dir"),
        Err("err: chdir /nonesuch/dir: no such file or directory: stderr: ".to_owned())
    );
    let (bin, host) = stand_in("", &[]);
    let invocation = Invocation {
        verb: "version",
        args: &[],
        env: &[],
        dir: "/tmp",
    };
    let program = bin.join("go");
    assert_eq!(
        host.go(&invocation, &|| false),
        Err(format!(
            "err: fork/exec {}: exec format error: stderr: ",
            program.display()
        ))
    );
    fs::remove_dir_all(bin).unwrap();
    let nowhere = Surroundings::default();
    assert_eq!(
        nowhere.go(&invocation, &|| false),
        Err(concat!(
            "err: go command required, not found: ",
            r#"exec: "go": executable file not found in $PATH: stderr: "#
        )
        .to_owned())
    );
}

#[test]
fn a_command_whose_request_is_cancelled_is_killed() {
    // The command ends by itself after a while, so that a runner
    // that does not kill it fails the test and leaves nothing behind.
    let waits = "#!/bin/sh\necho waiting >&2\ni=0\nwhile [ $i -lt 3000000 ]; do i=$((i+1)); done\n";
    let (bin, host) = stand_in(waits, &[]);
    let invocation = Invocation {
        verb: "env",
        args: &[],
        env: &[],
        dir: "/tmp",
    };
    // The command is asked about a few times before it is given up.
    let polls = Cell::new(0);
    let cancelled = || {
        polls.set(polls.get() + 1);
        polls.get() > 3
    };
    assert_eq!(
        host.go(&invocation, &cancelled),
        Err("err: context canceled: stderr: waiting\n".to_owned())
    );
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn the_driver_is_named_by_the_setting_the_server_or_a_program() {
    let driver = |more: &[(&str, &str)], wishes: &str, program: bool| {
        let (bin, host) = stand_in(ANSWERS, more);
        if program {
            let file = bin.join("gopackagesdriver");
            fs::write(&file, "").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut settings = Settings::default();
        let wishes: Value<'_> = json::parse(wishes.as_bytes()).unwrap();
        assert_eq!(settings.set(&wishes), None);
        let env = fetch(&host, "/tmp", &settings, &|| false).unwrap();
        let found = env.driver.replace(bin.to_str().unwrap(), "$BIN");
        fs::remove_dir_all(bin).unwrap();
        (found, env.gowork)
    };
    let of_server = [("GOPACKAGESDRIVER", "/s/driver"), ("GOWORK", "/s/go.work")];
    let set = r#"{"env":{"GOPACKAGESDRIVER":"/e/driver","GOWORK":"off"}}"#;
    assert_eq!(
        driver(&of_server, set, true),
        ("/e/driver".into(), "off".into())
    );
    assert_eq!(
        driver(&of_server, "{}", true),
        ("/s/driver".into(), "/s/go.work".into())
    );
    assert_eq!(
        driver(&[], "{}", true),
        ("$BIN/gopackagesdriver".into(), String::new())
    );
    assert_eq!(driver(&[], "{}", false), (String::new(), String::new()));
    // `off` in the setting stops the look at the server and the
    // programs, `off` at the server the look at the programs.
    let off = r#"{"env":{"GOPACKAGESDRIVER":"off"}}"#;
    assert_eq!(driver(&of_server, off, true).0, "");
    assert_eq!(driver(&[("GOPACKAGESDRIVER", "off")], "{}", true).0, "");
    let empty = r#"{"env":{"GOPACKAGESDRIVER":""}}"#;
    assert_eq!(driver(&of_server, empty, true).0, "");
}

/// One run of the stand-in in `host`, in the directory `dir`, with the
/// subcommand `verb` and the variables `env`.
fn run(host: &Surroundings, verb: &str, env: &[(&str, &str)], dir: &str) -> String {
    let invocation = Invocation {
        verb,
        args: &[],
        env,
        dir,
    };
    let out = host.go(&invocation, &|| false).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn a_command_gets_the_variables_of_the_server_and_no_others() {
    // A variable of this process that the shell does not set itself.
    let named = |name: &OsString| {
        let name = name.to_str().unwrap_or_default();
        let plain = name.bytes().all(|byte| byte.is_ascii_uppercase());
        plain && !["PATH", "PWD", "OLDPWD", "IFS", "OPTIND", "PPID", "EXTRA"].contains(&name)
    };
    let own = env::vars_os().map(|(name, _)| name).find(named).unwrap();
    let own = own.to_str().unwrap();
    let script = format!("#!/bin/sh\nprintf '%s|%s' \"$EXTRA\" \"${{{own}-unset}}\"\n");
    let (bin, host) = stand_in(&script, &[("EXTRA", "one"), ("EXTRA", "two")]);
    // Of two with one name the server reads the first and a command
    // the last, as in Go.
    assert_eq!(host.text("EXTRA"), "one");
    assert_eq!(run(&host, "env", &[], "/tmp"), "two|unset");
    assert_eq!(run(&host, "env", &[("EXTRA", "set")], "/tmp"), "set|unset");
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn a_command_is_told_its_directory_whatever_the_setting_says() {
    let bin = recorded::scratch("gocommand").unwrap();
    // The command prints the variable its subcommand names.
    std::os::unix::fs::symlink("/usr/bin/printenv", bin.join("go")).unwrap();
    let path = ("PATH".into(), bin.clone().into_os_string());
    let host = Surroundings::new([path, ("PWD".into(), "/server".into())]);
    let set = [("PWD", "/setting")];
    assert_eq!(run(&host, "PWD", &set, "/tmp"), "/tmp\n");
    // A folder without a path is asked about where the server runs,
    // and the command is told nothing of its directory.
    assert_eq!(run(&host, "PWD", &set, ""), "/setting\n");
    assert_eq!(run(&host, "PWD", &[], ""), "/server\n");
    let there = host.within("/tmp".into());
    assert_eq!(run(&there, "PWD", &set, ""), "/setting\n");
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn a_folder_without_a_path_is_asked_about_where_the_server_runs() {
    let (bin, host) = stand_in("#!/bin/sh\npwd\n", &[]);
    let here = env::current_dir().unwrap();
    assert_eq!(run(&host, "env", &[], ""), format!("{}\n", here.display()));
    let there = host.within(bin.clone());
    assert_eq!(run(&there, "env", &[], ""), format!("{}\n", bin.display()));
    // A folder with a path is asked about there all the same.
    assert_eq!(run(&there, "env", &[], "/tmp"), "/tmp\n");
    fs::remove_dir_all(bin).unwrap();
}

/// The server reads the editor from its standard input, which a
/// command must not read from.
#[cfg(target_os = "linux")]
#[test]
fn a_command_has_no_input() {
    let (bin, host) = stand_in("#!/bin/sh\n/usr/bin/readlink /proc/self/fd/0\n", &[]);
    assert_eq!(run(&host, "env", &[], "/tmp"), "/dev/null\n");
    fs::remove_dir_all(bin).unwrap();
}

#[test]
fn the_end_of_a_command_is_worded_as_go_words_it() {
    let cases = [
        (3 << 8, "exit status 3"),
        (9, "signal: killed"),
        (31, "signal: bad system call"),
        (24, "signal: CPU time limit exceeded"),
        // A signal Go has no name for, and a command that left a core.
        (34, "signal: signal 34"),
        (6 | 0x80, "signal: aborted (core dumped)"),
    ];
    for (raw, want) in cases {
        assert_eq!(ending(ExitStatus::from_raw(raw)), want);
    }
    // The names of Go's `syscall` package for Linux, in the order of
    // the numbers.
    let names = concat!(
        "hangup,interrupt,quit,illegal instruction,trace/breakpoint trap,aborted,bus error,",
        "floating point exception,killed,user defined signal 1,segmentation fault,",
        "user defined signal 2,broken pipe,alarm clock,terminated,stack fault,child exited,",
        "continued,stopped (signal),stopped,stopped (tty input),stopped (tty output),",
        "urgent I/O condition,CPU time limit exceeded,file size limit exceeded,",
        "virtual timer expired,profiling timer expired,window changed,I/O possible,",
        "power failure,bad system call",
    );
    let said: Vec<String> = (1..=31)
        .map(|signal| ending(ExitStatus::from_raw(signal)).replacen("signal: ", "", 1))
        .collect();
    assert_eq!(said.join(","), names);
}

#[test]
fn an_empty_path_names_no_directory_and_an_empty_part_names_this_one() {
    // Cargo runs the tests of a crate in its directory, where this
    // script is one that may be run.
    let script = "tools/gofixtures/record.sh";
    let looked = |path: &str| look(Some(OsStr::new(path)), script);
    assert_eq!(looked(""), Found::Nowhere);
    assert_eq!(looked(":"), Found::Relative);
    assert_eq!(looked("/nonesuch:"), Found::Relative);
    assert_eq!(look(None, script), Found::Nowhere);
}
