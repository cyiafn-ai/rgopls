//! Lines for a number of bytes instead of a time.

use std::fs;
use std::io::{self, Write as _};

/// The bytes under `key` in the text of Linux's `/proc/<pid>/status`.
fn field(status: &str, key: &str) -> Option<usize> {
    let line = status.lines().find_map(|line| line.strip_prefix(key))?;
    let kilobytes: usize = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

/// One number of the memory the process holds, in bytes, as Linux reports
/// it under `key`: `VmRSS:` is what it holds now and `VmHWM:` the most it
/// ever held. `None` where the system does not report it.
#[must_use]
pub fn memory(key: &str) -> Option<usize> {
    field(&fs::read_to_string("/proc/self/status").ok()?, key)
}

/// Prints the line of a case whose three numbers are one number of bytes.
///
/// # Errors
///
/// When standard output cannot be written to.
pub fn weigh(name: &str, bytes: usize, work: usize) -> io::Result<()> {
    writeln!(
        io::stdout().lock(),
        "{name}\t{bytes}\t{bytes}\t{bytes}\t{work}"
    )
}

#[cfg(test)]
mod tests {
    use super::field;

    #[test]
    fn a_field_of_the_status_is_read_in_bytes() {
        let status = "Name:\tbench\nVmHWM:\t    2048 kB\nVmRSS:\t       3 kB\nThreads:\t1\n";
        assert_eq!(field(status, "VmHWM:"), Some(2_097_152));
        assert_eq!(field(status, "VmRSS:"), Some(3072));
        assert_eq!(field(status, "VmSwap:"), None);
        assert_eq!(field(status, "Threads:"), None);
    }
}
