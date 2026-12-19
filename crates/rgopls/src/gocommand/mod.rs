//! The `go` command as gopls runs it: `internal/gocommand` of
//! `golang.org/x/tools`, and what gopls asks the command about a
//! folder.

mod env;
mod look;
#[cfg(test)]
#[cfg(unix)]
mod tests;

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use std::{fs, thread};

pub use env::{RELEASE_TAGS, env_args, fetch, values, version};
pub use look::{Found, look};

use crate::oserror::{path_error, worded};

/// How often a command that runs is asked whether its request was
/// cancelled. Its end is noticed at once.
const POLL: Duration = Duration::from_millis(5);

/// What a `go` command starts with: the variables of the environment
/// of the server, and its working directory.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    /// Each variable and its value, in the order of the environment.
    variables: Vec<(OsString, OsString)>,
    /// The working directory of the server, where a command runs that
    /// names none. Without one it is that of this process.
    dir: Option<PathBuf>,
}

/// One run of the `go` command: gopls's `gocommand.Invocation`.
#[derive(Clone, Copy, Debug)]
pub struct Invocation<'a> {
    /// The subcommand, such as `env`.
    pub verb: &'a str,
    /// Its arguments.
    pub args: &'a [&'a str],
    /// The variables it gets on top of those of the server, each a
    /// name and a value. A later one counts over an earlier one.
    pub env: &'a [(&'a str, &'a str)],
    /// The directory it runs in, or nothing for that of the server.
    pub dir: &'a str,
}

/// Why a `go` command has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No `go` command is in `PATH`.
    Missing,
    /// The command did not start, for the reason Go gives.
    Unstarted(String),
    /// The command ended, and not well: Go's words for its exit code
    /// or the signal that ended it.
    Ended(String),
    /// The command was killed because its request was cancelled.
    GivenUp,
}

impl Failure {
    /// The error as Go's `os/exec` words it.
    #[must_use]
    pub fn raw(&self) -> Cow<'_, str> {
        match self {
            Self::Missing => r#"exec: "go": executable file not found in $PATH"#.into(),
            Self::Unstarted(why) | Self::Ended(why) => why.into(),
            Self::GivenUp => "context canceled".into(),
        }
    }

    /// Whether the command ran and ended by itself: Go's
    /// `exec.ExitError`.
    #[must_use]
    pub const fn ended(&self) -> bool {
        matches!(self, Self::Ended(_))
    }
}

/// What a run of the `go` command came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// What the command wrote to its standard output.
    pub out: Vec<u8>,
    /// What it wrote to its standard error.
    pub err: Vec<u8>,
    /// Why that is no answer, if it is none.
    pub failure: Option<Failure>,
}

impl Ran {
    /// What gopls says of a run that failed: its "friendly" error,
    /// with what the command wrote to its standard error.
    #[must_use]
    pub fn friendly(&self) -> Option<String> {
        let failure = self.failure.as_ref()?;
        let missing = matches!(failure, Failure::Missing);
        let found = if missing {
            "go command required, not found: "
        } else {
            ""
        };
        let stderr = gounicode::lossy(&self.err);
        let raw = failure.raw();
        Some(format!("err: {found}{raw}: stderr: {stderr}"))
    }

    /// The standard output of a run that succeeded.
    ///
    /// # Errors
    ///
    /// The friendly error of a run that failed.
    pub fn answer(self) -> Result<Vec<u8>, String> {
        match self.friendly() {
            Some(error) => Err(error),
            None => Ok(self.out),
        }
    }
}

/// The output of a command on one of its two streams.
enum Part {
    /// The standard output.
    Out(Vec<u8>),
    /// The standard error.
    Err(Vec<u8>),
}

impl Surroundings {
    /// The surroundings with the variables `variables`.
    pub fn new<V: IntoIterator<Item = (OsString, OsString)>>(variables: V) -> Self {
        Self {
            variables: variables.into_iter().collect(),
            dir: None,
        }
    }

    /// The same surroundings with `dir` as the working directory, for
    /// a server that does not have this process to itself.
    #[must_use]
    pub fn within(mut self, dir: PathBuf) -> Self {
        self.dir = Some(dir);
        self
    }

    /// The working directory of the server, if it can be told.
    #[must_use]
    pub fn here(&self) -> Option<PathBuf> {
        self.dir.clone().or_else(|| std::env::current_dir().ok())
    }

    /// The value of the variable `name`: Go's `os.Getenv`, which takes
    /// the first of two with one name.
    #[must_use]
    pub fn variable(&self, name: &str) -> Option<&OsStr> {
        let mut variables = self.variables.iter();
        let found = variables.find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_os_str())
    }

    /// The value of the variable `name` as text, and nothing for one
    /// that is not set.
    #[must_use]
    pub fn text(&self, name: &str) -> String {
        let value = self.variable(name).unwrap_or_default();
        value.to_string_lossy().into_owned()
    }

    /// The value that the command of `invocation` finds for the
    /// variable `name`: the invocation's, where a later one counts
    /// over an earlier one, or else the server's.
    #[must_use]
    pub fn seen(&self, invocation: &Invocation<'_>, name: &str) -> String {
        let mut added = invocation.env.iter().rev();
        if let Some((_, value)) = added.find(|(key, _)| *key == name) {
            return (*value).to_owned();
        }
        // A command gets the last of two variables with one name.
        let mut own = self.variables.iter().rev();
        let found = own.find(|(key, _)| key == name);
        found.map_or_else(String::new, |(_, value)| {
            value.to_string_lossy().into_owned()
        })
    }

    /// Starts the command of `invocation`, or says why it does not
    /// start, in the words of Go's `os/exec`.
    fn start(&self, invocation: &Invocation<'_>) -> Result<Child, Failure> {
        let program = match look(self.variable("PATH"), "go") {
            Found::Nowhere => return Err(Failure::Missing),
            Found::Relative => {
                let relative = "cannot run executable found relative to current directory";
                return Err(Failure::Unstarted(format!(r#"exec: "go": {relative}"#)));
            }
            Found::There(program) => program,
        };
        let mut command = Command::new(&program);
        command.arg(invocation.verb).args(invocation.args);
        command.env_clear().envs(self.variables.iter().cloned());
        command.envs(invocation.env.iter().copied());
        let dir = invocation.dir;
        if dir.is_empty() {
            // A folder without a path, which an empty URI names: the
            // command runs where the server does.
            if let Some(home) = &self.dir {
                command.current_dir(home);
            }
        } else {
            // Go looks at the directory first, to say what is wrong
            // with it and not with the program.
            fs::metadata(dir)
                .map_err(|error| Failure::Unstarted(path_error("chdir", dir, &error)))?;
            command.env("PWD", dir).current_dir(dir);
        }
        command.stdin(Stdio::null());
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let started = command.spawn();
        started.map_err(|error| {
            Failure::Unstarted(format!(
                "fork/exec {}: {}",
                program.display(),
                worded(&error)
            ))
        })
    }

    /// Runs the `go` command of `invocation` and returns what came of
    /// it: gopls's `gocommand.Runner.RunRaw`. A command whose request
    /// was cancelled, which `cancelled` tells, is killed.
    pub fn run(&self, invocation: &Invocation<'_>, cancelled: &dyn Fn() -> bool) -> Ran {
        let mut child = match self.start(invocation) {
            Ok(child) => child,
            Err(failure) => {
                return Ran {
                    failure: Some(failure),
                    ..Ran::default()
                };
            }
        };
        let written = collect(&mut child, cancelled);
        let failure = match child.wait() {
            _ if written.given_up => Some(Failure::GivenUp),
            Ok(status) if status.success() => None,
            Ok(status) => Some(Failure::Ended(ending(status))),
            Err(error) => Some(Failure::Unstarted(worded(&error))),
        };
        Ran {
            out: written.out,
            err: written.err,
            failure,
        }
    }

    /// Runs the `go` command of `invocation` and returns what it wrote
    /// to its standard output, or why that is no answer, in the words
    /// of gopls: its `gocommand.Runner.Run`.
    ///
    /// # Errors
    ///
    /// When the command is not found, does not start, fails or is
    /// given up: the error and what the command wrote to its standard
    /// error.
    pub fn go(
        &self,
        invocation: &Invocation<'_>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, String> {
        self.run(invocation, cancelled).answer()
    }
}

/// What a command wrote until its streams ended.
#[derive(Default)]
struct Written {
    /// Whether the command was killed because its request was
    /// cancelled.
    given_up: bool,
    /// What it wrote to its standard output.
    out: Vec<u8>,
    /// What it wrote to its standard error.
    err: Vec<u8>,
}

/// Reads the two streams of `child` to their ends and returns what was
/// on them. When `cancelled` says so meanwhile, the command is killed.
fn collect(child: &mut Child, cancelled: &dyn Fn() -> bool) -> Written {
    let (parts, read) = mpsc::channel();
    let streams = (child.stdout.take(), child.stderr.take());
    if let (Some(mut stdout), Some(mut stderr)) = streams {
        let to_out = parts.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            // What was read before a stream failed still counts.
            let _failed = stdout.read_to_end(&mut bytes);
            to_out.send(Part::Out(bytes))
        });
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _failed = stderr.read_to_end(&mut bytes);
            parts.send(Part::Err(bytes))
        });
    }
    let mut written = Written::default();
    for _ in 0..2 {
        loop {
            match read.recv_timeout(POLL) {
                Ok(Part::Out(bytes)) => written.out = bytes,
                Ok(Part::Err(bytes)) => written.err = bytes,
                Err(RecvTimeoutError::Timeout) if written.given_up || !cancelled() => continue,
                Err(RecvTimeoutError::Timeout) => {
                    written.given_up = true;
                    // A command that ended by itself meanwhile is not
                    // there to kill, which is as good.
                    let _gone = child.kill();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => {}
            }
            break;
        }
    }
    written
}

/// How a command that did not succeed ended, in the words of Go's
/// `os.ProcessState`.
fn ending(status: ExitStatus) -> String {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        let dumped = std::os::unix::process::ExitStatusExt::core_dumped(&status);
        let core = if dumped { " (core dumped)" } else { "" };
        return format!("signal: {}{core}", look::signal(signal));
    }
    let code = status.code().unwrap_or(-1);
    format!("exit status {code}")
}
