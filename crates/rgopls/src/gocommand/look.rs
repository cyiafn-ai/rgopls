//! Where a program is, as Go's `exec.LookPath` finds it, and the names
//! Go has for signals.

use std::env;
use std::ffi::OsStr;
use std::path::PathBuf;

/// What a look for a program finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// No directory of `PATH` has the program.
    Nowhere,
    /// The first directory that has it is not absolute. Go does not
    /// run such a program.
    Relative,
    /// It is there to run, at this path.
    There(PathBuf),
}

/// Looks for the program `name` in the directories of `path`, the
/// value of `PATH`: Go's `exec.LookPath`, which takes the first file
/// anybody may run.
#[must_use]
pub fn look(path: Option<&OsStr>, name: &str) -> Found {
    // Go splits an empty `PATH` into no directories. An empty
    // directory in a longer one is the working directory, there as
    // here.
    let path = path.filter(|path| !path.is_empty());
    for dir in path.into_iter().flat_map(env::split_paths) {
        let program = dir.join(name);
        let runs = program.metadata().is_ok_and(|found| {
            #[cfg(unix)]
            let runs = std::os::unix::fs::PermissionsExt::mode(&found.permissions()) & 0o111 != 0;
            #[cfg(not(unix))]
            let runs = true;
            found.is_file() && runs
        });
        if runs && dir.is_absolute() {
            return Found::There(program);
        } else if runs {
            return Found::Relative;
        }
    }
    Found::Nowhere
}

/// What Go calls the signal with the number `number` on Linux: its
/// `syscall.Signal.String`.
pub(super) fn signal(number: i32) -> String {
    const NAMES: [&str; 31] = [
        "hangup",
        "interrupt",
        "quit",
        "illegal instruction",
        "trace/breakpoint trap",
        "aborted",
        "bus error",
        "floating point exception",
        "killed",
        "user defined signal 1",
        "segmentation fault",
        "user defined signal 2",
        "broken pipe",
        "alarm clock",
        "terminated",
        "stack fault",
        "child exited",
        "continued",
        "stopped (signal)",
        "stopped",
        "stopped (tty input)",
        "stopped (tty output)",
        "urgent I/O condition",
        "CPU time limit exceeded",
        "file size limit exceeded",
        "virtual timer expired",
        "profiling timer expired",
        "window changed",
        "I/O possible",
        "power failure",
        "bad system call",
    ];
    let place = usize::try_from(number)
        .ok()
        .and_then(|at| at.checked_sub(1));
    let name = place.and_then(|place| NAMES.get(place));
    name.map_or_else(|| format!("signal {number}"), |&name| name.to_owned())
}
