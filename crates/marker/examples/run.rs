//! Runs marker tests against a language server and says how each ended.
//!
//! Usage: `run <directory of tests> <server> [arguments of the server]`.
//! With `RGOPLS_ONLY` set, only the tests whose name holds its value run.
//! `RGOPLS_TIMEOUT` is how many seconds a test waits for the server
//! before it fails, which is 120 without it.
//! The server needs the `go` command it should use first in `PATH`.

use std::env;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{self, Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

use marker::{Ended, Host, Outcome, Suite};

/// One line for a test, and the reasons under it when it failed.
fn line(ended: &Ended) -> String {
    let Ended { name, outcome } = ended;
    match outcome {
        Outcome::Passed => format!("pass\t{name}\n"),
        Outcome::Skipped(reason) => {
            let reason = reason.lines().next().unwrap_or_default();
            format!("skip\t{name}\t{reason}\n")
        }
        Outcome::Failed(errors) => {
            let errors = errors.join("\n").replace('\n', "\n    ");
            format!("FAIL\t{name}\n    {errors}\n")
        }
    }
}

/// Runs the tests under `tests` and writes the report.
fn run(tests: &Path, server: &[String]) -> io::Result<bool> {
    let Some((program, arguments)) = server.split_first() else {
        return Err(io::Error::other("no server"));
    };
    let host = Host::detect().ok_or_else(|| io::Error::other("no go command"))?;
    let scratch = env::temp_dir().join(format!("rgopls-marker-run-{}", process::id()));
    fs::create_dir_all(&scratch)?;
    let only = env::var("RGOPLS_ONLY").unwrap_or_default();
    let timeout = match env::var("RGOPLS_TIMEOUT") {
        Ok(seconds) => seconds.parse().map_err(|error| {
            io::Error::other(format!("RGOPLS_TIMEOUT is no number: {seconds}: {error}"))
        })?,
        Err(_) => 120,
    };
    let suite = Suite {
        tests,
        scratch: &scratch,
        only: &only,
        jobs: thread::available_parallelism().map_or(4, usize::from),
        host,
        timeout: Duration::from_secs(timeout),
    };
    let ended = marker::run_all(&suite, || {
        let mut command = Command::new(program);
        command.args(arguments).stderr(Stdio::null());
        command
    });
    fs::remove_dir_all(&scratch)?;
    let ended = ended.map_err(|error| io::Error::other(format!("{}: {error}", tests.display())))?;
    let mut out = io::stdout().lock();
    let mut counts = [0_usize; 3];
    for ended in &ended {
        out.write_all(line(ended).as_bytes())?;
        let kind = match ended.outcome {
            Outcome::Passed => 0,
            Outcome::Failed(_) => 1,
            Outcome::Skipped(_) => 2,
        };
        if let Some(count) = counts.get_mut(kind) {
            *count += 1;
        }
    }
    let [passed, failed, skipped] = counts;
    writeln!(out, "{passed} passed, {failed} failed, {skipped} skipped")?;
    Ok(failed == 0)
}

/// Writes `message` to the standard error. The result is the exit code
/// for a run that could not start.
fn refuse(message: &str) -> ExitCode {
    let mut err = io::stderr().lock();
    match writeln!(err, "run: {message}") {
        Ok(()) => ExitCode::from(2),
        Err(_) => ExitCode::from(3),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let Some((tests, server @ [_, ..])) = arguments.split_first() else {
        return refuse("usage: run <directory of tests> <server> [arguments of the server]");
    };
    match run(Path::new(tests), server) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => refuse(&error.to_string()),
    }
}
