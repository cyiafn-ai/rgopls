//! A program that a test writes and then runs.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

/// What the shell does to write its first argument to the file its
/// second argument names.
const WRITE: &str = r#"printf '%s' "$1" > "$2""#;

/// Writes the shell script `text` to `path` as a program anybody may
/// run.
///
/// A shell writes the file, not this process. A file that is open for
/// writing cannot be run, and a process that another thread starts
/// keeps every open file of this one for a moment, so a script written
/// here and run at once fails now and then with "text file busy".
///
/// # Errors
///
/// When there is no `/bin/sh`, or it cannot write the file.
pub fn program(path: &Path, text: &str) -> io::Result<()> {
    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", WRITE, "sh", text]).arg(path);
    if !shell.status()?.success() {
        return Err(io::Error::other("the shell did not write the program"));
    }
    runnable(path)
}

/// Lets anybody run the file `path`.
#[cfg(unix)]
fn runnable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// Lets anybody run the file `path`, which its name decides here.
#[cfg(not(unix))]
fn runnable(path: &Path) -> io::Result<()> {
    fs::metadata(path).map(|_| ())
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::program;
    use crate::scratch;

    #[test]
    fn a_written_program_runs_and_holds_its_text() {
        let dir = scratch("recorded").unwrap();
        let path = dir.join("say");
        let text = "#!/bin/sh\nprintf '%s|%s' \"it's\" \"$1\"\n";
        program(&path, text).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        let said = Command::new(&path).arg("a b").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout), "it's|a b");
        // A place that is not there is an error, not a panic.
        assert!(program(&dir.join("none/say"), text).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
