//! The file system of the machine, as the `go` command sees it.

use std::fs;
use std::io::{self, ErrorKind};
use std::time::{Duration, SystemTime};

use super::files::{Entry, Files, Folder, Kind};

/// How long ago a file must have changed for the `go` command to read
/// its directory through its index.
const SETTLED: Duration = Duration::from_secs(2);

/// What an entry that is no directory is, by the facts of the entry
/// itself and not of what a link leads to.
fn kind_of(facts: &fs::Metadata) -> Kind {
    if facts.is_file() {
        Kind::File
    } else {
        Kind::Other
    }
}

/// The file system of the machine.
#[derive(Clone, Copy, Debug)]
pub struct Disk {
    /// When the listing began.
    now: SystemTime,
}

impl Disk {
    /// The file system as it is now.
    #[must_use]
    pub fn new() -> Self {
        Self::at(SystemTime::now())
    }

    /// The file system for a listing that began at `now`.
    #[must_use]
    pub const fn at(now: SystemTime) -> Self {
        Self { now }
    }

    /// Whether a file that changed at `changed` counts as fresh: the
    /// `go` command asks whether less than two seconds went by, which
    /// holds for a time that is still to come.
    fn is_fresh(&self, changed: SystemTime) -> bool {
        self.now
            .duration_since(changed)
            .map_or(true, |age| age < SETTLED)
    }
}

impl Default for Disk {
    fn default() -> Self {
        Self::new()
    }
}

impl Files for Disk {
    fn read_dir(&self, dir: &str) -> io::Result<Folder> {
        let mut folder = Folder::default();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "a name that is no UTF-8",
                ));
            };
            let kind = if entry.file_type()?.is_dir() {
                Kind::Dir
            } else {
                let facts = entry.metadata()?;
                folder.fresh = folder.fresh || self.is_fresh(facts.modified()?);
                kind_of(&facts)
            };
            folder.entries.push(Entry {
                name: name.into(),
                kind,
            });
        }
        folder
            .entries
            .sort_by(|one, other| one.name.cmp(&other.name));
        Ok(folder)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        fs::read(path)
    }
}
