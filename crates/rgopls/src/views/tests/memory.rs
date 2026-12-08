//! A file tree in memory with open files over it, as the recorder has
//! one inside gopls.

use std::borrow::Cow;
use std::collections::BTreeMap;

use super::super::Source;
use crate::kind::Kind;

/// An open file: the kind the editor gave it, if gopls knows it, and
/// its text.
pub type Open = (Option<Kind>, Vec<u8>);

/// Files by their paths, and open files by their URIs.
#[derive(Debug, Default)]
pub struct Memory {
    /// The text of each file on disk, by its path.
    pub files: BTreeMap<String, Vec<u8>>,
    /// The kind and the text of each open file, by its URI as the
    /// editor wrote it.
    pub open: BTreeMap<String, Open>,
}

impl Memory {
    /// A tree with the files `files`, each a name and a text, under the
    /// directory `/w`.
    pub fn under_w(files: &[(&str, &str)]) -> Self {
        let rooted = |&(name, text): &(&str, &str)| (format!("/w/{name}"), text.into());
        Self {
            files: files.iter().map(rooted).collect(),
            open: BTreeMap::new(),
        }
    }

    /// Go's error for reading `path`, which is no file here. `raw` is
    /// the path as the URI has it.
    fn refused(&self, raw: &str, path: &str) -> String {
        let below = |dir: &str| {
            path.strip_prefix(dir)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        let under_a_file = self.files.keys().any(|file| below(file));
        let above = format!("{}/", path.trim_end_matches('/'));
        if under_a_file {
            format!("stat {raw}: not a directory")
        } else if self.files.keys().any(|file| file.starts_with(&above)) {
            format!("read {raw}: is a directory")
        } else {
            format!("stat {raw}: no such file or directory")
        }
    }
}

impl Source for Memory {
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        if let Some((_, text)) = self.open.get(uri) {
            return Ok(Cow::Borrowed(text));
        }
        let raw = protocol::path_of(uri).unwrap_or_default();
        let path = gopath::clean(&raw);
        let file = self.files.get(&path);
        file.map(|text| Cow::Borrowed(&**text))
            .ok_or_else(|| self.refused(&raw, &path))
    }

    fn language(&self, uri: &str) -> Option<Kind> {
        let (kind, _) = self.open.get(uri)?;
        *kind
    }
}
