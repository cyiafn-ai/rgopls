//! The texts of open files that are not saved, as the `go` command is
//! handed them: `gocommand.WriteOverlays`, which go/packages calls
//! once for a load. Each text is a file of a directory made for the
//! load, and a file of JSON there says which path each stands in for.

use std::fs::{self, DirBuilder};
use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::gocommand::Surroundings;
use crate::oserror::path_error;

/// The text of an open file that is not what the file on disk holds,
/// behind the path of the file.
pub type Unsaved<'a> = (&'a str, &'a [u8]);

/// How often a name that is taken is tried again with another number,
/// as in Go's `os.MkdirTemp`.
const TRIES: u32 = 10_000;

/// The directory of one load with the texts in it. It goes when this
/// does.
#[derive(Debug)]
pub struct Overlaid {
    /// The directory.
    dir: PathBuf,
    /// The flag that names its file of JSON to the `go` command.
    flag: String,
}

/// Go's error for the step `step` that failed on `path`.
fn failed(step: &str, path: &Path, error: &std::io::Error) -> String {
    path_error(step, &path.to_string_lossy(), error)
}

/// Makes a directory `gocommand-<number>` where `host` keeps its
/// temporary files, as Go's `os.MkdirTemp` does.
fn fresh(host: &Surroundings) -> Result<PathBuf, String> {
    let temp = host.text("TMPDIR");
    let temp = Path::new(if temp.is_empty() { "/tmp" } else { &temp });
    let mut last = None;
    for _ in 0..TRIES {
        let number = RandomState::new().build_hasher().finish() >> 32;
        let dir = temp.join(format!("gocommand-{number}"));
        match DirBuilder::new().create(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(failed("mkdir", &dir, &error)),
        }
    }
    let pattern = temp.join("gocommand-*");
    let error = last.unwrap_or_else(|| ErrorKind::AlreadyExists.into());
    Err(failed("mkdirtemp", &pattern, &error))
}

impl Overlaid {
    /// The flag that tells the `go` command of the texts.
    pub fn flag(&self) -> &str {
        &self.flag
    }

    /// Writes `unsaved`, which is in the order of the paths, for the
    /// commands of a load in the surroundings `host`, or nothing if
    /// there is no text to write.
    ///
    /// # Errors
    ///
    /// Go's error for the directory or the file that could not be
    /// written, which is then the error of the load.
    pub fn write(host: &Surroundings, unsaved: &[Unsaved<'_>]) -> Result<Option<Self>, String> {
        if unsaved.is_empty() {
            return Ok(None);
        }
        let dir = fresh(host)?;
        let list = dir.join("overlay.json");
        let flag = format!("-overlay={}", list.to_string_lossy());
        // From here on the directory goes with what is returned.
        let made = Self { dir, flag };
        let mut json = String::from("{\"replace\":{");
        for (place, (path, text)) in unsaved.iter().enumerate() {
            // Each name starts with a number of its own, so that two
            // files of one name in two directories stay apart.
            let base = path.rsplit('/').next().unwrap_or(path);
            let file = made.dir.join(format!("{}-{base}", place + 1));
            fs::write(&file, text).map_err(|error| failed("open", &file, &error))?;
            if place > 0 {
                json.push(',');
            }
            json::write_str(&mut json, path);
            json.push(':');
            json::write_str(&mut json, &file.to_string_lossy());
        }
        json.push_str("}}");
        fs::write(&list, json).map_err(|error| failed("open", &list, &error))?;
        Ok(Some(made))
    }
}

impl Drop for Overlaid {
    fn drop(&mut self) {
        // Go does not look at whether the directory could be removed.
        drop(fs::remove_dir_all(&self.dir));
    }
}
