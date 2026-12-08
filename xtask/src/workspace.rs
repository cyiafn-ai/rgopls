//! The repository as the checks see it: every file, by path relative to the root.

use std::fs;
use std::path::{Path, PathBuf};

/// Root directories that hold no reviewed files.
const SKIPPED_ROOT_DIRS: [&str; 2] = [".git", "target"];

/// A snapshot of the repository's file listing.
#[derive(Debug)]
pub struct Workspace {
    root: PathBuf,
    files: Vec<PathBuf>,
}

impl Workspace {
    /// Loads the checkout this binary was built from.
    pub fn load() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .ok_or("the xtask crate has no parent directory")?;
        let mut files = Vec::new();
        collect(root, Path::new(""), &mut files)?;
        files.sort();
        Ok(Self {
            root: root.to_path_buf(),
            files,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every file, sorted, relative to the root.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn read(&self, file: &Path) -> Result<String, String> {
        fs::read_to_string(self.root.join(file))
            .map_err(|error| format!("cannot read {}: {error}", file.display()))
    }
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let failure = |error| format!("cannot list {}: {error}", root.join(dir).display());
    for entry in fs::read_dir(root.join(dir)).map_err(failure)? {
        let entry = entry.map_err(failure)?;
        let path = dir.join(entry.file_name());
        if !entry.file_type().map_err(failure)?.is_dir() {
            files.push(path);
        } else if !SKIPPED_ROOT_DIRS
            .iter()
            .any(|skipped| path == Path::new(skipped))
        {
            collect(root, &path, files)?;
        }
    }
    Ok(())
}
