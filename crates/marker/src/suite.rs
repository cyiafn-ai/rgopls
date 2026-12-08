//! The directory of the tests.

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use fake::{Config, Editor, EditorError, Sandbox};

use crate::archive::Test;
use crate::outcome::Outcome;
use crate::play::{self, Server, Setup};
use crate::skip::Host;

/// The names of the tests under `dir`: its `.txt` files, each as its path
/// below `dir` with `/` between the elements, in order.
///
/// # Errors
///
/// When a directory cannot be read.
pub fn names(dir: &Path) -> io::Result<Vec<String>> {
    let files = txtar::files_under(dir)?;
    let tests = files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "txt"));
    let below = tests.filter_map(|file| file.strip_prefix(dir).ok());
    let names = below.map(|path| {
        let elements: Vec<_> = path
            .iter()
            .map(|element| element.to_string_lossy())
            .collect();
        elements.join("/")
    });
    Ok(names.collect())
}

/// How to run every test of a directory.
#[derive(Clone, Copy, Debug)]
pub struct Suite<'a> {
    /// The directory of the tests.
    pub tests: &'a Path,
    /// An empty directory for the sandboxes.
    pub scratch: &'a Path,
    /// Only the tests whose name holds this text run. Empty for all.
    pub only: &'a str,
    /// How many tests run at a time.
    pub jobs: usize,
    /// The machine.
    pub host: Host,
    /// How long a test waits for the server before it fails.
    pub timeout: Duration,
}

/// How a test of a suite ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The name of the test.
    pub name: String,
    /// How it ended.
    pub outcome: Outcome,
}

/// Runs the test named `name`, the one at `index`, against a server that
/// is started with `server`.
fn run_one<F>(suite: &Suite<'_>, server: &F, index: usize, name: &str) -> Outcome
where
    F: Fn() -> Command,
{
    let root = suite.scratch.join(index.to_string());
    let content = fs::read(suite.tests.join(name)).and_then(|content| {
        fs::create_dir_all(&root)?;
        Ok(content)
    });
    let content = match content {
        Ok(content) => content,
        Err(error) => return Outcome::Failed(vec![error.to_string()]),
    };
    let test = match Test::load(name, &content) {
        Ok(test) => test,
        Err(error) => return Outcome::Failed(vec![error.to_string()]),
    };
    let setup = Setup {
        root: &root,
        host: suite.host,
        timeout: suite.timeout,
    };
    play::run(&test, &setup, |sandbox, config, mcp| {
        launch(sandbox, config, &mut server(), mcp)
    })
}

/// What tells gopls to answer the Model Context Protocol on a free port
/// of this machine. It logs the port.
const LISTEN: &str = "-mcp.listen=localhost:0";

/// Starts the server `command` and connects an editor to it. With `mcp`
/// the server is told to answer the Model Context Protocol too, and
/// has to log where it does within the time the editor waits.
fn launch(
    sandbox: &Sandbox,
    config: &Config<'_>,
    command: &mut Command,
    mcp: bool,
) -> Result<Server, EditorError> {
    if !mcp {
        let editor = Editor::launch(sandbox, config, command)?;
        return Ok(Server { editor, mcp: None });
    }
    command.arg(LISTEN).stderr(Stdio::piped());
    let mut editor = Editor::launch(sandbox, config, command)?;
    let addresses = editor.take_stderr().map(mcp::watch);
    let address = addresses.and_then(|addresses| addresses.recv_timeout(config.timeout).ok());
    let address = address
        .ok_or_else(|| EditorError::Timeout("the address the server answers MCP on".into()))?;
    Ok(Server {
        editor,
        mcp: Some(address),
    })
}

/// Runs every test of `suite`, each against a server of its own that is
/// started with `server`. The result is sorted by name.
///
/// # Errors
///
/// When the directory of the tests cannot be read.
pub fn run_all<F>(suite: &Suite<'_>, server: F) -> io::Result<Vec<Ended>>
where
    F: Fn() -> Command + Sync,
{
    let mut names = names(suite.tests)?;
    names.retain(|name| name.contains(suite.only));
    Ok(run_named(suite, &names, server))
}

/// Runs the tests `names` of `suite`, each against a server of its own.
///
/// The server is started with `server`. What the suite says of the
/// tests to run does not count. The result is sorted by name, and a
/// name that is no test fails.
pub fn run_named<F>(suite: &Suite<'_>, names: &[String], server: F) -> Vec<Ended>
where
    F: Fn() -> Command + Sync,
{
    let next = AtomicUsize::new(0);
    let ended = Mutex::new(Vec::with_capacity(names.len()));
    let work = || {
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(name) = names.get(index) else {
                break;
            };
            let outcome = run_one(suite, &server, index, name);
            let mut ended = ended.lock().unwrap_or_else(PoisonError::into_inner);
            ended.push(Ended {
                name: name.clone(),
                outcome,
            });
        }
    };
    thread::scope(|scope| {
        for _ in 0..suite.jobs.max(1) {
            scope.spawn(work);
        }
    });
    let mut ended = ended.into_inner().unwrap_or_else(PoisonError::into_inner);
    ended.sort_by(|left, right| left.name.cmp(&right.name));
    ended
}

/// The names in a list of tests: one a line, and `#` starts a comment.
#[must_use]
pub fn listed(list: &str) -> Vec<&str> {
    let lines = list
        .lines()
        .map(|line| line.split('#').next().unwrap_or(line).trim());
    lines.filter(|line| !line.is_empty()).collect()
}

/// Compares how the tests ended with a list of the tests that pass.
///
/// The list is read as [`listed`] reads it. The result says what is
/// wrong: a listed test that failed or does not exist, and
/// a test that passed and is not listed. A test that did not run is
/// neither.
#[must_use]
pub fn against_list(list: &str, ended: &[Ended]) -> Vec<String> {
    let listed = listed(list);
    let mut wrong = Vec::new();
    for name in &listed {
        if ended.iter().all(|ended| ended.name != *name) {
            wrong.push(format!("{name} is listed and is no test"));
        }
    }
    for Ended { name, outcome } in ended {
        let is_listed = listed.contains(&&**name);
        match outcome {
            Outcome::Passed if !is_listed => wrong.push(format!("{name} passes and is not listed")),
            Outcome::Failed(errors) if is_listed => {
                wrong.push(format!(
                    "{name} is listed and fails:\n  {}",
                    errors.join("\n  ")
                ));
            }
            Outcome::Passed | Outcome::Failed(_) | Outcome::Skipped(_) => {}
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Duration;

    use super::{Ended, Suite, against_list, run_all, run_named};
    use crate::{GO_MINOR, Host, Outcome};

    fn ended(name: &str, outcome: Outcome) -> Ended {
        Ended {
            name: name.to_owned(),
            outcome,
        }
    }

    #[test]
    fn a_list_is_held_to_the_tests_that_pass() {
        let failed = Outcome::Failed(vec!["one".to_owned(), "two".to_owned()]);
        let all = [
            ended("pass.txt", Outcome::Passed),
            ended("dir/pass.txt", Outcome::Passed),
            ended("fail.txt", failed.clone()),
            ended("listed-fail.txt", failed),
            ended("skip.txt", Outcome::Skipped("no".to_owned())),
            ended("listed-skip.txt", Outcome::Skipped("no".to_owned())),
        ];
        let list = "# The tests that pass.\n\n  dir/pass.txt  # a comment\nlisted-fail.txt\n\
                    listed-skip.txt\ngone.txt\n";
        let wrong = [
            "gone.txt is listed and is no test",
            "pass.txt passes and is not listed",
            "listed-fail.txt is listed and fails:\n  one\n  two",
        ];
        assert_eq!(against_list(list, &all), wrong);
        assert_eq!(
            against_list("pass.txt\ndir/pass.txt", all.split_at(3).0),
            [""; 0]
        );
    }

    /// A directory with five tests and a file that is none, and an empty
    /// directory beside it.
    fn five_tests() -> PathBuf {
        let dir = recorded::scratch("marker-suite").unwrap();
        fs::create_dir_all(dir.join("tests/sub")).unwrap();
        fs::create_dir_all(dir.join("scratch")).unwrap();
        let source = "-- go.mod --\nmodule example.com\n-- a.go --\npackage a //@NOTE\n";
        let files = [
            ("b.txt", source.replace("NOTE", "loc(a, \"a\")")),
            (
                "sub/later.txt",
                source.replace("NOTE", "mcptool(\"a\", \"b\")"),
            ),
            ("a-skip.txt", format!("-- skip --\nNo.\n{source}")),
            (
                "sub/broken.txt",
                format!("-- flags --\n-nonsense\n{source}"),
            ),
            (
                "sub/mcp.txt",
                format!("-- flags --\n-mcp\n{source}").replace("NOTE", ""),
            ),
            ("notes.md", "Not a test.".to_owned()),
        ];
        for (name, content) in &files {
            fs::write(dir.join("tests").join(name), content).unwrap();
        }
        dir
    }

    /// The first reason a test failed for.
    fn reason(ended: &Ended) -> &str {
        let Outcome::Failed(reasons) = &ended.outcome else {
            panic!("{ended:?}");
        };
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        reasons.first().unwrap()
    }

    /// A suite of five tests runs against a program that is no server:
    /// each ends as it must, in the order of the names, and nothing is
    /// left of the sandboxes.
    #[test]
    fn a_suite_runs_each_test_against_a_server_of_its_own() {
        let dir = five_tests();
        let (tests, scratch) = (dir.join("tests"), dir.join("scratch"));
        let suite = Suite {
            tests: &tests,
            scratch: &scratch,
            only: "",
            jobs: 3,
            host: Host {
                go_command: GO_MINOR,
                cgo: true,
            },
            timeout: Duration::from_secs(20),
        };
        let all = run_all(&suite, || Command::new("true")).unwrap();
        let names: Vec<&str> = all.iter().map(|ended| &*ended.name).collect();
        assert_eq!(
            names,
            [
                "a-skip.txt",
                "b.txt",
                "sub/broken.txt",
                "sub/later.txt",
                "sub/mcp.txt"
            ]
        );
        let [skipped, connects, broken, later, mcp] = &*all else {
            panic!("{all:?}");
        };
        assert_eq!(skipped.outcome, Outcome::Skipped("No.".to_owned()));
        for connects in [connects, later, mcp] {
            assert!(reason(connects).starts_with("connecting: "), "{connects:?}");
        }
        assert!(reason(broken).contains("nonsense"), "{broken:?}");
        let left = fs::read_dir(&scratch).unwrap().filter_map(Result::ok);
        let full = |entry: &fs::DirEntry| {
            fs::read_dir(entry.path()).is_ok_and(|mut inside| inside.next().is_some())
        };
        assert_eq!(left.filter(full).count(), 0);
        let suite = Suite {
            only: "sub/",
            jobs: 0,
            ..suite
        };
        let some = run_all(&suite, || Command::new("true")).unwrap();
        // How a program that is no server fails to connect differs.
        let some: Vec<&str> = some.iter().map(|ended| &*ended.name).collect();
        assert_eq!(some, names.split_at(2).1);
        // By name, whatever the suite picks, also a test that is none.
        let picked = ["gone.txt", "a-skip.txt"].map(str::to_owned);
        let picked = run_named(&suite, &picked, || Command::new("true"));
        let [skipped, gone] = &*picked else {
            panic!("{picked:?}");
        };
        assert!(reason(gone).contains("No such file"), "{gone:?}");
        assert_eq!(skipped.outcome, Outcome::Skipped("No.".to_owned()));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A server in the shell, for a test that fails once the workspace
    /// is loaded: it answers `initialize`, reports the load, and reads
    /// the six lines of `initialize`, `initialized` and the head of
    /// `shutdown` before it answers that and reads `exit`. `LOG` is
    /// where it says it listens when it is started with the flag for
    /// MCP, which the shell has as `$0`.
    const SERVER: &str = r#"
reply() { printf 'Content-Length: %s\r\n\r\n%s' "${#1}" "$1"; }
case "$0" in -mcp.listen=localhost:0) LOG;; esac
exec 2>&-
reply '{"jsonrpc":"2.0","id":1,"result":{"capabilities":{}}}'
reply '{"jsonrpc":"2.0","method":"$/progress","params":{"token":1,"value":{"kind":"begin","title":"diagnosing initial workspace load"}}}'
reply '{"jsonrpc":"2.0","method":"$/progress","params":{"token":1,"value":{"kind":"end"}}}'
for line in 1 2 3 4 5 6; do read -r line; done
reply '{"jsonrpc":"2.0","id":2,"result":null}'
read -r line
"#;

    /// A test with the flag for MCP starts its server with the flag
    /// that makes gopls listen, and connects where the server logs
    /// that it does.
    #[test]
    fn a_test_with_mcp_connects_where_its_server_listens() {
        let dir = five_tests();
        let (tests, scratch) = (dir.join("tests"), dir.join("scratch"));
        let suite = Suite {
            tests: &tests,
            scratch: &scratch,
            only: "sub/mcp",
            jobs: 1,
            host: Host {
                go_command: GO_MINOR,
                cgo: true,
            },
            timeout: Duration::from_secs(20),
        };
        // Nothing listens on the port.
        let logs = [
            "echo 'mcp.go:71: Gopls MCP server: listening on 127.0.0.1:1' >&2",
            "true",
        ];
        let ends = logs.map(|log| {
            let script = SERVER.replace("LOG", log);
            let server = || {
                let mut command = Command::new("sh");
                command.args(["-c", &script]);
                command
            };
            let all = run_all(&suite, server).unwrap();
            let [Ended { outcome, .. }] = &*all else {
                panic!("{all:?}");
            };
            let Outcome::Failed(reasons) = outcome else {
                panic!("{outcome:?}");
            };
            reasons.join("\n")
        });
        let refused = "fail to connect to mcp server: connecting: ";
        assert!(ends[0].starts_with(refused), "{ends:?}");
        assert_eq!(
            ends[1],
            "connecting: timed out waiting for the address the server answers MCP on"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
