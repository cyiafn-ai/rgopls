//! The directory of the tests.

use std::io;
use std::path::Path;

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
