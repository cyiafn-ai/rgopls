//! The files that a list of document changes leaves behind: upstream's
//! `changedFiles`. Nothing is changed in the editor or on disk.

use std::env;
use std::fs;
use std::io;
use std::path::Path;

use gosyntax::literal::quote;
use json::Value;
use protocol::Mapper;

use crate::locate;
use crate::outcome::Halt;
use crate::run::Run;
use crate::wire;

/// A file that changes touched, and what it holds after them. A file
/// that was deleted holds nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    /// The path below the working directory.
    pub name: String,
    pub content: Vec<u8>,
}

/// What the changes so far have made of one file. It has no content once
/// it is deleted.
#[derive(Debug)]
struct Written {
    uri: String,
    content: Option<Vec<u8>>,
}

/// The files that the changes so far have touched, in the order touched.
#[derive(Debug)]
struct Latest<'r, 't> {
    run: &'r Run<'t>,
    written: Vec<Written>,
}

/// Go's words for why a file cannot be looked at.
fn stat_error(call: &str, path: &str, error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::NotFound {
        format!("{call} {path}: no such file or directory")
    } else {
        format!("{call} {path}: {error}")
    }
}

/// The paths of the files below `dir` that are no directory and no link,
/// sorted as text.
fn files_below(dir: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(path) = pending.pop() {
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
        } else if !kind.is_symlink() {
            files.push(path.to_string_lossy().into_owned());
        }
    }
    files.sort_unstable();
    Ok(files)
}

/// The files below `dir`, which may be a path from the working
/// directory, by their paths from there: upstream's `ListFiles`.
fn list_files(run: &Run<'_>, dir: &str) -> io::Result<Vec<String>> {
    let files = files_below(&Path::new(&run.workdir).join(dir))?;
    let below = files.iter().map(|file| locate::below(run, file).to_owned());
    Ok(below.collect())
}

/// The last part of a path that has slashes between its parts.
fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The text a change has under `key`.
fn text<'v>(change: &'v Value<'_>, key: &str) -> &'v str {
    change.get(key).and_then(Value::as_str).unwrap_or_default()
}

impl Latest<'_, '_> {
    /// What a file holds now. A file that was never open in the editor,
    /// or that a change deleted, cannot be read.
    fn read(&self, uri: &str) -> Result<&[u8], String> {
        if let Some(written) = self.written.iter().find(|written| written.uri == uri) {
            let content = written.content.as_deref();
            return content.ok_or_else(|| format!("read: file {uri} was deleted"));
        }
        let name = locate::rel_path(self.run, uri);
        let buffer = self.run.editor.buffer(&name);
        buffer.ok_or_else(|| format!("no mapper for {}", quote(&name)))
    }

    /// Makes a file hold `content`, or deletes it when there is none.
    fn write(&mut self, uri: &str, content: Option<Vec<u8>>) {
        match self.written.iter_mut().find(|written| written.uri == uri) {
            Some(written) => written.content = content,
            None => self.written.push(Written {
                uri: uri.to_owned(),
                content,
            }),
        }
    }

    /// Makes the text edits of a change in a file.
    fn edit(&mut self, uri: &str, edits: Option<&Value<'_>>) -> Result<(), String> {
        let edits = edits.map_or_default(wire::text_edits);
        let mapper = Mapper::new(self.read(uri)?);
        let patched = protocol::apply_text_edits(&mapper, &edits);
        self.write(uri, Some(patched.map_err(|error| error.to_string())?));
        Ok(())
    }

    /// Moves the content of one file to another name.
    fn rename_file(&mut self, old: &str, new: &str) -> Result<(), String> {
        let content = self.read(old)?.to_vec();
        self.write(old, None);
        self.write(new, Some(content));
        Ok(())
    }

    /// Renames a file, or every file below a directory to the same name
    /// in another. Upstream takes only the last part of each name, so the
    /// files of inner directories land in the new directory itself. It
    /// also means to refuse a name that is taken, but looks at the old
    /// name, which is gone by then: no rename is refused here either.
    fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        let path_of = |uri| protocol::path_of(uri).map_err(|error| error.to_string());
        let (old_path, new_path) = (path_of(old)?, path_of(new)?);
        let found = fs::metadata(&*old_path);
        let found = found.map_err(|error| stat_error("stat", &old_path, &error))?;
        if !found.is_dir() {
            return self.rename_file(old, new);
        }
        let files = list_files(self.run, &old_path);
        let files = files.map_err(|error| stat_error("lstat", &old_path, &error))?;
        for file in files {
            let name = base(&file);
            let from = protocol::uri_from_path(&format!("{old_path}/{name}"));
            let to = protocol::uri_from_path(&format!("{new_path}/{name}"));
            self.rename_file(&from, &to)?;
        }
        Ok(())
    }

    /// Deletes a file. A directory with files in it stays, unless the
    /// change says to delete those too: then upstream deletes files of
    /// the same names below the directory its test binary runs in, and so
    /// does this, below the directory of this process.
    fn delete(&mut self, uri: &str, recursive: bool) -> Result<(), Halt> {
        if self.read(uri).is_ok() {
            self.write(uri, None);
            return Ok(());
        }
        let name = locate::rel_path(self.run, uri);
        let files = list_files(self.run, &name).map_err(|error| {
            let path = Path::new(&self.run.workdir).join(&name);
            Halt::Fatal(stat_error("lstat", &path.to_string_lossy(), &error))
        })?;
        if files.is_empty() {
            return Err(Halt::Error(format!(
                "DeleteFile {uri}: file does not exist"
            )));
        }
        if recursive {
            let here = env::current_dir().unwrap_or_default();
            for file in files {
                let path = here.join(file);
                self.write(&protocol::uri_from_path(&path.to_string_lossy()), None);
            }
        }
        Ok(())
    }

    /// Makes one change.
    fn change(&mut self, change: &Value<'_>) -> Result<(), Halt> {
        if let Some(document) = change.get("textDocument") {
            let done = self.edit(text(document, "uri"), change.get("edits"));
            return done.map_err(Halt::Error);
        }
        let kind = change.get("kind").and_then(Value::as_str);
        match kind {
            Some("rename") => {
                let done = self.rename(text(change, "oldUri"), text(change, "newUri"));
                done.map_err(Halt::Error)
            }
            Some("create") => {
                let uri = text(change, "uri");
                if self.read(uri).is_ok() {
                    return Err(Halt::Error(format!("CreateFile {uri}: file exists")));
                }
                self.write(uri, Some(Vec::new()));
                Ok(())
            }
            Some("delete") => {
                let options = change.get("options");
                let recursive = options.and_then(|options| options.get("recursive"));
                let recursive = recursive.and_then(Value::as_bool).unwrap_or(false);
                self.delete(text(change, "uri"), recursive)
            }
            Some(_) | None => {
                let kind = kind.map_or_else(|| "%!q(<nil>)".to_owned(), quote);
                Err(Halt::Error(format!(
                    "unmarshaling result: DocumentChanges: unexpected kind: {kind}"
                )))
            }
        }
    }
}

/// The files that the document changes `changes` touch and what each
/// holds after them, sorted by name. The changes are made to what the
/// editor has open.
///
/// # Errors
///
/// [`Halt::Error`] when a change cannot be made, in upstream's words, and
/// [`Halt::Fatal`] where upstream ends the test.
pub fn changed_files(run: &Run<'_>, changes: Option<&Value<'_>>) -> Result<Vec<Changed>, Halt> {
    let written = Vec::new();
    let mut latest = Latest { run, written };
    for change in changes.and_then(Value::as_array).unwrap_or_default() {
        latest.change(change)?;
    }
    let files = latest.written.into_iter().map(|written| Changed {
        name: locate::rel_path(run, &written.uri),
        content: written.content.unwrap_or_default(),
    });
    let mut files: Vec<Changed> = files.collect();
    files.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::files_below;

    #[test]
    fn the_files_below_a_directory_are_listed_in_the_order_of_their_paths() {
        let dir = recorded::scratch("marker-files").unwrap();
        for inner in ["a/x", "a-b", "empty"] {
            fs::create_dir_all(dir.join(inner)).unwrap();
        }
        for file in ["b.go", "a/x/deep.go", "a-b/c.go", "a.go"] {
            fs::write(dir.join(file), "").unwrap();
        }
        symlink(dir.join("a.go"), dir.join("link.go")).unwrap();
        let files = files_below(&dir).unwrap();
        let root = format!("{}/", dir.display());
        let names: Vec<&str> = files
            .iter()
            .map(|file| file.trim_start_matches(&*root))
            .collect();
        assert_eq!(names, ["a-b/c.go", "a.go", "a/x/deep.go", "b.go"]);
        assert_eq!(files_below(&dir.join("empty")).unwrap(), [""; 0]);
        assert_eq!(files_below(&dir.join("b.go")).unwrap().len(), 1);
        files_below(&dir.join("nowhere")).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
    }
}
