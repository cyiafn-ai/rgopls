//! Which views a session has: gopls's zero-config algorithm.
//!
//! A view is one build of a part of the workspace: the module of a
//! `go.mod`, the modules of a `go.work`, a directory under `GOPATH` or
//! a directory on its own, for one system and one processor. gopls
//! makes one for each workspace folder, and more for open files that
//! the views of the folders do not hold or do not build.

mod define;
mod modules;
mod port;
mod relevant;
mod table;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::Memory;

use std::borrow::Cow;
use std::collections::BTreeSet;

pub use define::find_root;
pub use port::{Build, Host, Judge, constraint_file};
pub use relevant::matching;

use crate::kind::Kind;
use crate::settings::{Flag, Settings};

/// The Go environment of a folder, as the `go` command tells it there:
/// gopls's `GoEnv`. The views of the folder are chosen by `goos`,
/// `goarch`, `gopath`, `go111module`, `gowork` and `driver`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoEnv {
    /// `GOOS`.
    pub goos: String,
    /// `GOARCH`.
    pub goarch: String,
    /// `GOCACHE`.
    pub gocache: String,
    /// `GOMODCACHE`.
    pub gomodcache: String,
    /// `GOPATH`.
    pub gopath: String,
    /// `GOPRIVATE`.
    pub goprivate: String,
    /// `GOFLAGS`.
    pub goflags: String,
    /// `GO111MODULE`.
    pub go111module: String,
    /// `GOTOOLCHAIN`.
    pub gotoolchain: String,
    /// `GOROOT`.
    pub goroot: String,
    /// The release of Go that the command is, as the number after
    /// `go1.`.
    pub go_version: i64,
    /// What `go version` prints.
    pub go_version_output: String,
    /// `GOWORK` as the environment sets it, not as the `go` command
    /// finds it.
    pub gowork: String,
    /// The driver that lists packages in place of the `go` command, or
    /// nothing.
    pub driver: String,
}

/// A workspace folder: gopls's `Folder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The URI of the folder, as the editor wrote it.
    pub dir: String,
    /// The settings of the folder.
    pub settings: Settings,
    /// The Go environment in the folder.
    pub env: GoEnv,
}

/// How the packages of a view are found: gopls's `ViewType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewType {
    /// A driver lists them.
    GoPackagesDriver,
    /// They are under a directory of `GOPATH`, with no module.
    Gopath,
    /// They are the packages of one module.
    GoMod,
    /// They are the packages of the modules of a `go.work` file.
    GoWork,
    /// They are the files of one directory, in no module and not under
    /// `GOPATH`.
    AdHoc,
}

impl ViewType {
    /// gopls's name for the type, as its logs have it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GoPackagesDriver => "GoPackagesDriver",
            Self::Gopath => "GOPATH",
            Self::GoMod => "GoMod",
            Self::GoWork => "GoWork",
            Self::AdHoc => "AdHoc",
        }
    }
}

/// What a view is, before anything is loaded: gopls's `viewDefinition`.
/// Two that are equal are one view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// Which folder the view is for, by its place among the folders.
    pub folder: usize,
    /// How its packages are found.
    pub kind: ViewType,
    /// The URI of the directory the `go` command runs in.
    pub root: String,
    /// The URI of the nearest `go.mod` file, or nothing.
    pub gomod: String,
    /// The URI of the `go.work` file, or nothing.
    pub gowork: String,
    /// The URIs of the `go.mod` files of the modules the view works on,
    /// or why the `go.work` file does not say.
    pub modules: Result<BTreeSet<String>, String>,
    /// The system and the processor the view builds for, where they are
    /// not those of the folder.
    pub port: Option<(&'static str, &'static str)>,
    /// Whether the view turns `GOWORK` off: it is for a module that the
    /// `go.work` file leaves out.
    pub gowork_off: bool,
}

impl Definition {
    /// What the view adds to the environment of the `go` command, each
    /// as `NAME=value`, sorted: gopls's `EnvOverlay`.
    #[must_use]
    pub fn env_overlay(&self) -> Vec<String> {
        let port = self.port.into_iter();
        let mut overlay: Vec<String> = port
            .flat_map(|(goos, goarch)| [format!("GOARCH={goarch}"), format!("GOOS={goos}")])
            .collect();
        overlay.extend(self.gowork_off.then(|| "GOWORK=off".to_owned()));
        overlay
    }
}

/// Where the text of a file comes from: gopls's `file.Source`.
pub trait Source {
    /// The text of the file `uri`: what the editor has if it is open
    /// there, and what is on disk otherwise.
    ///
    /// # Errors
    ///
    /// Go's error for a file that cannot be read.
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String>;

    /// The kind the editor gave the file `uri` when it opened it, if
    /// the file is open and the editor named a language gopls knows.
    fn language(&self, uri: &str) -> Option<Kind>;

    /// Whether the file `uri` can be read: gopls's `fileExists`. An
    /// open file exists also when it is not on disk.
    fn exists(&self, uri: &str) -> bool {
        self.read(uri).is_ok()
    }
}

/// The path of the file `uri` names, or nothing for a URI that names
/// none. A session only keeps URIs that name a file.
fn path(uri: &str) -> Cow<'_, str> {
    protocol::path_of(uri).unwrap_or_default()
}

/// Whether `path` is `dir` or below it, by the names alone: Go's
/// `InDir`, which gopls copies from the `go` command.
#[must_use]
pub fn in_dir(dir: &str, path: &str) -> bool {
    let Some(rest) = path.strip_prefix(dir) else {
        return false;
    };
    if rest.is_empty() {
        return true;
    }
    if dir.is_empty() || dir.ends_with('/') {
        return true;
    }
    rest.starts_with('/')
}

/// The views among `views` that may have a package with the file
/// `uri`, by their places there, with the files read from `source`:
/// [`Workspace::relevant`] for views that are kept apart from their
/// folders.
#[must_use]
pub fn relevant<S: Source>(source: &S, uri: &str, views: &[&Definition]) -> Vec<usize> {
    relevant::relevant(source, uri, views)
}

/// The kind of the file `uri`, read from `source`: what the editor
/// named it, or else what its name says. gopls's `fileKind`.
pub fn kind_of<S: Source>(source: &S, uri: &str) -> Option<Kind> {
    source.language(uri).or_else(|| Kind::of_path(&path(uri)))
}

/// What decides the views of a session: where files come from, the
/// build of this process, and the folders.
#[derive(Debug)]
pub struct Workspace<'a, S> {
    /// Where the text of a file comes from.
    pub source: &'a S,
    /// What build constraints are judged with.
    pub build: &'a Build,
    /// The workspace folders, in the order the editor added them.
    pub folders: &'a [&'a Folder],
}

impl<S: Source> Workspace<'_, S> {
    /// The folder that the open file `uri` belongs to, with its place
    /// among the folders: the one with the longest URI that the file is
    /// in without a `vendor` directory between the two. Of two as long,
    /// it is the first.
    fn folder_of(&self, uri: &str) -> Option<(usize, &Folder)> {
        let vendored = |text: &str| text.matches("/vendor/").count();
        let file = path(uri);
        let mut longest: Option<(usize, &Folder)> = None;
        for (index, folder) in self.folders.iter().enumerate() {
            let longer = longest.is_none_or(|(_, longest)| folder.dir.len() > longest.dir.len());
            let below = vendored(uri) == vendored(&format!("{}/", folder.dir));
            if longer && in_dir(&path(&folder.dir), &file) && below {
                longest = Some((index, folder));
            }
        }
        longest
    }

    /// The views of the session when the files `open` are open: gopls's
    /// `selectViewDefs`.
    ///
    /// Each folder has a view. An open Go or assembly file in a folder
    /// whose views do not hold it, or hold it for no port it is built
    /// for, gets a view of its own unless the folder has `zeroConfig`
    /// off. The files are taken in the order given, and the order
    /// decides: a view made for one file may hold the next.
    #[must_use]
    pub fn select(&self, open: &[&str]) -> Vec<Definition> {
        let folders = self.folders.iter().enumerate();
        let mut views: Vec<Definition> = folders
            .map(|(index, folder)| define::define(self, index, folder, None))
            .collect();
        for &uri in open {
            let guessed = self.folder_of(uri);
            let Some((index, folder)) =
                guessed.filter(|(_, folder)| folder.settings.flag(Flag::ZERO_CONFIG))
            else {
                continue;
            };
            let relevant = self.relevant(uri, &views);
            if self.matching(uri, &views, &relevant).is_some() {
                continue;
            }
            let view = define::define(self, index, folder, Some(uri));
            if !views.contains(&view) {
                views.push(view);
            }
        }
        views
    }
    /// The views among `views` that may have a package with the file
    /// `uri`, whatever its build constraints, by their places there:
    /// gopls's `RelevantViews`.
    ///
    /// Only the views of one type are given, the first type of these
    /// that has any: `go.work` views with the module of the file or
    /// that are for the file itself, module views with its module,
    /// `GOPATH` views and then driver views whose root it is under,
    /// and views of its directory alone. Where the root counts, only
    /// the views with the longest root are given.
    #[must_use]
    pub fn relevant(&self, uri: &str, views: &[Definition]) -> Vec<usize> {
        relevant::relevant(self.source, uri, views)
    }

    /// The first of the views `relevant`, places among `views`, that
    /// builds the file `uri`: gopls's `matchingView`. A file that
    /// cannot be read or is no Go or assembly file is in the first
    /// view.
    #[must_use]
    pub fn matching(&self, uri: &str, views: &[Definition], relevant: &[usize]) -> Option<usize> {
        relevant::matching_in(self, uri, views, relevant)
    }
}
