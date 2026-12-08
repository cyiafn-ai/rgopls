//! What a test archive holds: upstream's `loadMarkerTest`.

use expect::Note;
use fake::Variable;
use json::Value;
use txtar::{Archive, File};

use crate::fault::LoadError;
use crate::flags::Flags;

/// What a file of a test archive is for. Its name says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `skip`: why the test does not run.
    Skip,
    /// `flags`: the flags of the test.
    Flags,
    /// `settings.json`: the settings the editor gives the server.
    Settings,
    /// `capabilities.json`: what the editor says it can do, laid over what
    /// the test editor says by default.
    Capabilities,
    /// `env`: the environment the server runs `go` in.
    Env,
    /// `@name` or `@name/path`: expected output.
    Golden,
    /// `proxy/...`: a file of a module that the Go proxy of the test serves.
    Proxy,
    /// Any other file: it is written to the working directory, and its
    /// notes are the test.
    Source,
}

impl Kind {
    /// The kind of the file named `name`.
    fn of(name: &str) -> Self {
        match name {
            "skip" => Self::Skip,
            "flags" => Self::Flags,
            "settings.json" => Self::Settings,
            "capabilities.json" => Self::Capabilities,
            "env" => Self::Env,
            _ if name.starts_with('@') => Self::Golden,
            _ if name.starts_with(PROXY) => Self::Proxy,
            _ => Self::Source,
        }
    }
}

/// What the name of every proxy file starts with.
const PROXY: &str = "proxy/";

/// A note and the file it is in.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The index of the file in the archive.
    pub file: usize,
    /// The note.
    pub note: Note,
}

/// A marker test.
#[derive(Clone, Debug)]
pub struct Test<'a> {
    /// The path of the archive below the directory of the tests.
    pub name: String,
    /// The archive as it is on disk.
    pub content: &'a [u8],
    /// The archive.
    pub archive: Archive<'a>,
    /// What each file of the archive is, in the order of the archive.
    pub kinds: Vec<Kind>,
    /// Why the test does not run, when it does not.
    pub skip: Option<String>,
    /// The flags.
    pub flags: Flags,
    /// The settings: an object, or null when the test has none.
    pub settings: Value<'static>,
    /// The environment, one entry for each name, in the order written.
    pub env: Vec<Variable>,
    /// The notes of every source file, in the order of the archive.
    pub notes: Vec<Placed>,
}

/// What the configuration files and the notes of an archive say.
struct Parts {
    skip: Option<String>,
    flags: Flags,
    settings: Value<'static>,
    env: Vec<Variable>,
    notes: Vec<Placed>,
}

impl<'a> Test<'a> {
    /// The test in the archive `content`, which is named `name`.
    ///
    /// # Errors
    ///
    /// When the archive is not a marker test: see [`LoadError`].
    pub fn load(name: &str, content: &'a [u8]) -> Result<Self, LoadError> {
        let archive = txtar::parse(content);
        if archive.files.is_empty() {
            return Err(LoadError::NoSections);
        }
        if find(&archive.comment, b"\n-- ").is_some() {
            return Err(LoadError::HeaderInComment);
        }
        let mut parts = Parts {
            skip: None,
            flags: Flags::default(),
            settings: Value::Null,
            env: Vec::new(),
            notes: Vec::new(),
        };
        let mut kinds = Vec::with_capacity(archive.files.len());
        for (index, file) in archive.files.iter().enumerate() {
            let earlier = archive.files.iter().take(index);
            if earlier.into_iter().any(|earlier| earlier.name == file.name) {
                return Err(LoadError::DuplicateSection(file.name.as_ref().into()));
            }
            let kind = Kind::of(&file.name);
            read(&mut parts, kind, index, file)?;
            kinds.push(kind);
        }
        Ok(Self {
            name: name.to_owned(),
            content,
            archive,
            kinds,
            skip: parts.skip,
            flags: parts.flags,
            settings: parts.settings,
            env: parts.env,
            notes: parts.notes,
        })
    }

    /// The files of one kind, in the order of the archive.
    pub fn files(&self, kind: Kind) -> impl Iterator<Item = &File<'a>> {
        let files = self.archive.files.iter().zip(&self.kinds);
        files.filter_map(move |(file, found)| (*found == kind).then_some(file))
    }

    /// The content of `capabilities.json`, when the test has one.
    #[must_use]
    pub fn capabilities(&self) -> Option<&[u8]> {
        self.files(Kind::Capabilities)
            .next()
            .map(|file| &*file.data)
    }

    /// The expected output `@id/path`, or `@id` when `path` is empty.
    #[must_use]
    pub fn golden(&self, id: &str, path: &str) -> Option<&[u8]> {
        let wanted = |file: &&File<'a>| golden_name(&file.name) == Some((id, path));
        self.files(Kind::Golden)
            .filter(wanted)
            .last()
            .map(|file| &*file.data)
    }

    /// The expected output below `@id`: each path and what is there.
    pub fn goldens<'s>(&'s self, id: &'s str) -> impl Iterator<Item = (&'s str, &'s [u8])> {
        self.files(Kind::Golden).filter_map(move |file| {
            let (found, path) = golden_name(&file.name)?;
            (found == id).then_some((path, &*file.data))
        })
    }
}

/// The id and the path of the expected output in the file named `name`.
#[must_use]
fn golden_name(name: &str) -> Option<(&str, &str)> {
    let name = name.strip_prefix('@')?;
    Some(name.split_once('/').unwrap_or((name, "")))
}

/// Where `needle` first is in `text`.
fn find(text: &[u8], needle: &[u8]) -> Option<usize> {
    text.windows(needle.len())
        .position(|window| window == needle)
}

/// Adds what one file of the archive says to `parts`.
fn read(parts: &mut Parts, kind: Kind, index: usize, file: &File<'_>) -> Result<(), LoadError> {
    match kind {
        Kind::Skip => {
            let reason = gounicode::lossy(&file.data).replace('\n', " ");
            let reason = gounicode::trim_space(reason.as_bytes());
            parts.skip = (!reason.is_empty()).then(|| gounicode::lossy(reason).into_owned());
        }
        Kind::Flags => parts.flags = Flags::parse(&file.data).map_err(LoadError::Flags)?,
        Kind::Settings => parts.settings = settings(&file.data)?,
        Kind::Env => {
            for word in gounicode::fields(&file.data) {
                let word = gounicode::lossy(word);
                let (name, value) = word
                    .split_once('=')
                    .ok_or_else(|| LoadError::Env(word.as_ref().into()))?;
                parts.env.retain(|variable| variable.name != name);
                parts.env.push(Variable {
                    name: name.to_owned(),
                    value: value.to_owned(),
                });
            }
        }
        Kind::Source => {
            let notes = source_notes(file)?;
            parts
                .notes
                .extend(notes.into_iter().map(|note| Placed { file: index, note }));
        }
        Kind::Capabilities | Kind::Golden | Kind::Proxy => {}
    }
    Ok(())
}

/// The settings in the text of a `settings.json`.
fn settings(text: &[u8]) -> Result<Value<'static>, LoadError> {
    let value = json::parse(text).map_err(|error| LoadError::Settings(error.to_string().into()))?;
    if value.is_null() || value.as_object().is_some() {
        Ok(value.into_owned())
    } else {
        Err(LoadError::Settings("not an object".into()))
    }
}

/// The notes of a source file, which must also be free of two mistakes
/// that upstream refuses.
fn source_notes(file: &File<'_>) -> Result<Vec<Note>, LoadError> {
    let name: Box<str> = file.name.as_ref().into();
    let notes = match expect::parse(&file.name, &file.data) {
        Ok(notes) => notes,
        Err(error) => return Err(LoadError::Notes { file: name, error }),
    };
    if let Some(at) = find(&file.data, b"// @") {
        let before = file.data.iter().take(at);
        let line = 1 + before.filter(|&&byte| byte == b'\n').count();
        return Err(LoadError::SpaceBeforeNote { file: name, line });
    }
    let is_go_mod = file.name.rsplit('/').next() == Some("go.mod");
    if is_go_mod && find(&file.data, b"module testdata").is_some() {
        return Err(LoadError::ModuleTestdata);
    }
    Ok(notes)
}
