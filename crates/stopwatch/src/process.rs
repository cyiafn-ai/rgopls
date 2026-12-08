//! What the benchmark of a crate does around its cases: the line of the
//! memory that an operation takes, and the walk over the files named on
//! the command line.

use std::error::Error;
use std::hint::black_box;
use std::io;
use std::path::Path;
use std::{env, fs};

use crate::memory::{memory, weigh};

/// Runs `operation` once and prints the line `grown`.
///
/// Its numbers are the bytes by which the most memory the process has
/// held grew while the operation ran, and the work it returns. Nothing
/// is printed where the system does not report its memory. Call it
/// before anything else of the same size has run, or the peak is already
/// there.
///
/// # Errors
///
/// When standard output cannot be written to.
pub fn grow<F: FnOnce() -> usize>(operation: F) -> io::Result<()> {
    let before = memory("VmHWM:");
    let work = black_box(operation());
    let after = memory("VmHWM:");
    match before.zip(after) {
        Some((before, after)) => weigh("grown", after - before, work),
        None => Ok(()),
    }
}

/// Calls `each` for every file named on the command line, with whether
/// it is the first, its name without the directory, and its bytes.
///
/// # Errors
///
/// When a file cannot be read, and what `each` returns.
pub fn files<F>(mut each: F) -> Result<(), Box<dyn Error>>
where
    F: FnMut(bool, &str, &[u8]) -> io::Result<()>,
{
    for (index, path) in env::args_os().skip(1).enumerate() {
        let src = fs::read(&path)?;
        let name = Path::new(&path).file_name().unwrap_or(path.as_os_str());
        each(index == 0, &name.to_string_lossy(), &src)?;
    }
    Ok(())
}
