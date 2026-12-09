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

/// What the system says of one entry of a directory.
struct Seen {
    /// What the entry is.
    kind: Kind,
    /// Whether it is a file that changed too lately for the index.
    is_fresh: bool,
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
    /// What `entry` is, by the facts of the entry itself.
    fn look(&self, entry: &fs::DirEntry) -> io::Result<Seen> {
        if entry.file_type()?.is_dir() {
            return Ok(Seen {
                kind: Kind::Dir,
                is_fresh: false,
            });
        }
        let facts = entry.metadata()?;
        Ok(Seen {
            kind: kind_of(&facts),
            is_fresh: self.is_fresh(facts.modified()?),
        })
    }

    /// The folder of the entries that the system `listed`. An entry
    /// that is gone by the time it is looked at is left out, as in a
    /// listing made a moment later: a file that comes and goes beside
    /// a module must not hide the module.
    fn folder(&self, listed: impl Iterator<Item = io::Result<fs::DirEntry>>) -> io::Result<Folder> {
        let mut folder = Folder::default();
        for entry in listed {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "a name that is no UTF-8",
                ));
            };
            let seen = match self.look(&entry) {
                Ok(seen) => seen,
                Err(gone) if gone.kind() == ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            folder.fresh |= seen.is_fresh;
            folder.entries.push(Entry {
                name: name.into(),
                kind: seen.kind,
            });
        }
        folder
            .entries
            .sort_by(|one, other| one.name.cmp(&other.name));
        Ok(folder)
    }
}

impl Default for Disk {
    fn default() -> Self {
        Self::new()
    }
}

impl Files for Disk {
    fn read_dir(&self, dir: &str) -> io::Result<Folder> {
        self.folder(fs::read_dir(dir)?)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        fs::read(path)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use recorded::scratch;

    use super::Disk;

    #[test]
    fn an_entry_that_is_gone_when_it_is_looked_at_is_left_out() {
        let scratch = scratch("golist-gone").unwrap();
        for name in ["a.go", "b.go", "c.go"] {
            fs::write(scratch.join(name), "package a\n").unwrap();
        }
        let listed: Vec<_> = fs::read_dir(&scratch).unwrap().collect();
        fs::remove_file(scratch.join("b.go")).unwrap();
        let folder = Disk::new().folder(listed.into_iter()).unwrap();
        let names: Vec<_> = folder.entries.iter().map(|entry| &*entry.name).collect();
        assert_eq!(names, ["a.go", "c.go"]);
        assert!(folder.fresh, "the files that stay are new");
        fs::remove_dir_all(scratch).unwrap();
    }
}
