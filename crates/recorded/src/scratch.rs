//! Empty directories for tests that write files.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, io, process};

/// Makes a new, empty directory for a test under the directory for
/// temporary files. `label` says in its name which crate made it.
///
/// The directory is one that was not there: a test that was stopped
/// leaves its directory behind, and a later process may get the same
/// number. A test that found the files of the other in its directory
/// would write through a link it finds there.
///
/// # Errors
///
/// When the directory cannot be made.
pub fn scratch(label: &str) -> io::Result<PathBuf> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let temp = env::temp_dir();
    fs::create_dir_all(&temp)?;
    loop {
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = temp.join(format!("rgopls-{label}-{}-{count}", process::id()));
        // Not `create_dir_all`: that one is content with a directory
        // that is there already.
        match fs::DirBuilder::new().create(&root) {
            Ok(()) => return Ok(root),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::scratch;

    /// A directory that a stopped test left behind is not handed out
    /// again to a process with the same number.
    #[test]
    fn a_scratch_directory_is_new() {
        let first = scratch("fresh").unwrap();
        let name = first.file_name().unwrap().to_str().unwrap();
        let (stem, count) = name.rsplit_once('-').unwrap();
        let count: usize = count.parse().unwrap();
        let left: Vec<_> = (1..40)
            .map(|more| first.with_file_name(format!("{stem}-{}", count + more)))
            .collect();
        for dir in &left {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("old"), "").unwrap();
        }
        let next = scratch("fresh").unwrap();
        assert_eq!(fs::read_dir(&next).unwrap().count(), 0);
        for dir in left.iter().chain([&first, &next]) {
            fs::remove_dir_all(dir).unwrap();
        }
    }
}
