//! The views of a session: one for each folder of the workspace that
//! the `go` command told the Go environment of. gopls's
//! `Session.NewView` and `createView`, and what its server says about
//! the Go releases its views run.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::mem;
use std::sync::{Arc, OnceLock};

use gosyntax::literal::quote;

use super::client::Level;
use super::diagnostics::Report;
use super::packages::Packages;
use super::round;
use super::server::{Server, State};
use super::unimported::ImportsEnv;
use crate::filters;
use crate::load::Native;
use crate::settings::{List, Settings};
use crate::typecheck::{Request, Typed};
use crate::views::{Definition, Folder, GoEnv, Workspace};

/// Why a view has no packages: gopls's `InitializationError`.
#[derive(Debug)]
pub struct Failure {
    /// The error of the load, or what is wrong with the files that
    /// say what to load. The user is shown it while files are open.
    pub main: String,
    /// What the error says of the `go.mod` files of the view.
    pub report: Report,
}

/// A view: gopls's `View` with its latest `Snapshot`.
#[derive(Debug)]
pub struct View {
    /// Its number among the views the server ever made, from 1. gopls
    /// counts the views of its process.
    pub id: u32,
    /// The folder it is the view of, shared with the other views of
    /// the folder as gopls shares its `Folder`.
    pub folder: Arc<Folder>,
    /// What it builds.
    pub definition: Definition,
    /// How many changes to the files the view has seen: the number
    /// of its snapshot.
    pub snapshot: u64,
    /// Whether the packages of the view were asked for since the
    /// files that say what to load last changed.
    pub loaded: bool,
    /// Why that load gave nothing.
    pub failure: Option<Failure>,
    /// The URIs of the files the `go` command was asked about one by
    /// one, in vain: gopls does not ask again until such a file
    /// changes what it says of its package.
    pub unloadable: BTreeSet<Box<str>>,
    /// The directories, each with a slash behind it, below which a
    /// list of the whole view leaves out what starts with a dot or
    /// an underscore and what is in a `testdata` directory.
    pub roots: Vec<Box<str>>,
    /// The URIs of the files gopls read for the view besides those of
    /// its definition: the `go.mod` files its `go.work` file names,
    /// every file that changed and every file something was said of
    /// when the view was last diagnosed, and the files for the
    /// compiler of every package a load found. gopls knows their
    /// directories.
    pub read: BTreeSet<Box<str>>,
    /// Which files of the folder the view leaves out: the setting
    /// `directoryFilters` and the module cache.
    pub filter: filters::Folder,
    /// The packages its loads found.
    pub packages: Packages,
    /// What lets `golist` answer its loads, once the first load asked
    /// for it: nothing where the `go` command must.
    pub native: OnceLock<Option<Native>>,
    /// The packages whose types were checked.
    pub typed: Typed,
    /// What goimports read of the Go environment, once a completion
    /// offered packages the file does not import.
    pub imports_env: Option<ImportsEnv>,
}

impl View {
    /// The checked packages of the view with what a check of them is
    /// told: the graph, the kind of the view and its Go release, and
    /// whether the editor reads related places (`related`).
    pub fn checker(&mut self, related: bool) -> (&mut Typed, Request<'_>) {
        let request = Request {
            graph: &self.packages.graph,
            kind: self.definition.kind,
            release: self.folder.env.go_version,
            related,
        };
        (&mut self.typed, request)
    }

    /// The path of the folder, as the editor wrote it.
    pub fn dir(&self) -> Cow<'_, str> {
        protocol::path_of(&self.folder.dir).unwrap_or_default()
    }

    /// What every log message about the view ends with: gopls's
    /// `Snapshot.Labels`.
    pub fn labels(&self) -> String {
        let id = quote(&self.id.to_string());
        let (snapshot, dir) = (self.snapshot, self.dir());
        format!("\n\tview_id={id}\n\tsnapshot={snapshot}\n\tdirectory={dir}")
    }

    /// Whether a list of the whole view would leave out the file
    /// `uri`, as the `go` command leaves out a file or a directory
    /// whose name starts with a dot or an underscore, and a directory
    /// `testdata`: gopls's `IgnoredFile`.
    pub fn ignores(&self, uri: &str) -> bool {
        let path = protocol::path_of(uri).unwrap_or_default();
        let left_out = |name: &str| name.starts_with(['.', '_']) || name == "testdata";
        let below = self
            .roots
            .iter()
            .filter_map(|root| path.strip_prefix(&**root));
        below.into_iter().any(|rest| rest.split('/').any(left_out))
    }

    /// Whether the view parsed the file `uri` as one that says what
    /// it works on: one of its `go.mod` files or its `go.work` file.
    pub fn parses(&self, uri: &str) -> bool {
        self.definition.gowork == uri || self.mod_files().any(|gomod| gomod == uri)
    }

    /// The system and the processor the view builds for.
    pub fn port(&self) -> (&str, &str) {
        let env = &self.folder.env;
        self.definition.port.unwrap_or((&env.goos, &env.goarch))
    }

    /// The URIs of the `go.mod` files of the modules the view works
    /// on, in order. A view whose `go.work` file does not say has
    /// none.
    pub fn mod_files(&self) -> impl Iterator<Item = &str> {
        let modules = self.definition.modules.as_ref().ok();
        modules.into_iter().flatten().map(String::as_str)
    }

    /// What gopls logs of a new view: where it is, what it builds and
    /// the Go environment of its folder, as Go's `%+v` prints that.
    fn created(&self) -> String {
        let env = &self.folder.env;
        let flags = self.folder.settings.list(List::BUILD_FLAGS).join(" ");
        format!(
            concat!(
                "Created View (#{})\n\tdirectory={}\n\tview_type={}\n\troot_dir={}",
                "\n\tgo_version={}\n\tbuild_flags=[{}]\n\tenv={{GOOS:{} GOARCH:{}",
                " GOCACHE:{} GOMODCACHE:{} GOPATH:{} GOPRIVATE:{} GOFLAGS:{}",
                " GO111MODULE:{} GOTOOLCHAIN:{} GOROOT:{} GoVersion:{}",
                " GoVersionOutput:{} ExplicitGOWORK:{} EffectiveGOPACKAGESDRIVER:{}}}",
                "\n\tenv_overlay=[{}]",
            ),
            self.id,
            self.dir(),
            quote(self.definition.kind.name()),
            quote(&self.definition.root),
            quote(env.go_version_output.trim_end_matches('\n')),
            flags,
            env.goos,
            env.goarch,
            env.gocache,
            env.gomodcache,
            env.gopath,
            env.goprivate,
            env.goflags,
            env.go111module,
            env.gotoolchain,
            env.goroot,
            env.go_version,
            env.go_version_output,
            env.gowork,
            env.driver,
            self.definition.env_overlay().join(" "),
        )
    }
}

/// The directories below which the `go` command leaves out files by
/// their names, for a view of `definition` in a folder with the Go
/// environment `env`: the module cache and the directories of the
/// modules, or else the source trees of `GOPATH`. Each ends in a
/// slash.
fn roots(definition: &Definition, env: &GoEnv) -> Vec<Box<str>> {
    let modules = definition.modules.as_ref().ok();
    let gomods = modules.into_iter().flatten();
    let mut dirs: Vec<String> = gomods
        .filter_map(|gomod| protocol::dir_path(gomod).ok())
        .collect();
    if dirs.is_empty() {
        // Go splits no list out of nothing.
        let entries = env.gopath.split(':').filter(|_| !env.gopath.is_empty());
        dirs.extend(entries.map(|entry| gopath::join(entry, "src")));
    } else {
        dirs.insert(0, gopath::clean(&env.gomodcache));
    }
    let slashed = |dir: String| format!("{dir}/").into_boxed_str();
    dirs.into_iter().map(slashed).collect()
}

/// Why a folder gets no view.
#[derive(Debug)]
pub enum Refused {
    /// A view of the same directory is there: gopls's `ErrViewExists`.
    Exists,
    /// Anything else, in the words of gopls.
    Because(String),
}

/// What tells one directory on disk from another, for the directory
/// at `path` if there is one: what Go's `os.SameFile` compares.
#[cfg(unix)]
pub fn identity(path: &str) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;
    let found = fs::metadata(path).ok()?;
    Some((found.dev(), found.ino()))
}

/// What tells one directory on disk from another, for the directory
/// at `path` if there is one: its path with every link followed.
#[cfg(not(unix))]
pub fn identity(path: &str) -> Option<std::path::PathBuf> {
    fs::canonicalize(path).ok()
}

/// The URI under which gopls remembers the folder `uri`: the clean
/// one, and for a folder without a path that of the directory the
/// server runs in. `None` for a URI without a place.
pub fn place<W: Write>(server: &Server<W>, uri: &str) -> Option<String> {
    if protocol::path_of(uri).ok()?.is_empty() {
        let here = server.host.here()?;
        return Some(protocol::uri_from_path(&here.to_string_lossy()));
    }
    protocol::cleaned(uri).ok()
}

/// Makes the view of the folder at `uri`, whose settings are
/// `settings` and whose Go environment is `env`, and returns its place
/// among the views: gopls's `NewView`. The packages of the view are
/// not loaded here.
///
/// # Errors
///
/// A session that was shut down takes no view, and a directory has one
/// view however its folders are written.
pub fn create<W: Write>(
    server: &mut Server<W>,
    uri: &str,
    settings: Settings,
    env: GoEnv,
) -> Result<usize, Refused> {
    if server.state == State::ShutDown {
        return Err(Refused::Because("session is shut down".into()));
    }
    let dir = protocol::path_of(uri).unwrap_or_default();
    if let Some(mine) = identity(&dir) {
        let same = |view: &View| identity(&view.dir()).as_ref() == Some(&mine);
        if server.views.iter().any(same) {
            return Err(Refused::Exists);
        }
    }
    let folder = Folder {
        dir: uri.to_owned(),
        settings,
        env,
    };
    let workspace = Workspace {
        source: &server.session,
        build: &server.build,
        folders: &[&folder],
    };
    // With no file to look at, the views of one folder are one view.
    let Some(definition) = workspace.select(&[]).pop() else {
        return Err(Refused::Because("rgopls: the folder has no view".into()));
    };
    let view = made(server, Arc::new(folder), definition);
    // gopls takes the folder for one with a view from now on.
    if let Some(place) = place(server, uri) {
        server.session.seek(&place);
    }
    server.views.push(view);
    Ok(server.views.len() - 1)
}

/// Makes the view of `folder` that `definition` describes, and logs
/// it: gopls's `createView`. Its packages are not loaded here.
fn made<W: Write>(server: &mut Server<W>, folder: Arc<Folder>, mut definition: Definition) -> View {
    // A view here knows its folder by itself, not by a place.
    definition.folder = 0;
    server.made += 1;
    let roots = roots(&definition, &folder.env);
    // The view reads every open file when it is made.
    let read = server.session.open().map(|(uri, _)| uri.into()).collect();
    let dir = protocol::path_of(&folder.dir).unwrap_or_default();
    let rules = folder.settings.list(List::DIRECTORY_FILTERS);
    let filter = filters::Folder::new(&dir, &folder.env.gomodcache, rules);
    let view = View {
        id: server.made,
        folder,
        definition,
        roots,
        snapshot: 0,
        loaded: false,
        failure: None,
        unloadable: BTreeSet::new(),
        read,
        filter,
        packages: Packages::default(),
        native: OnceLock::new(),
        imports_env: None,
        typed: Typed::default(),
    };
    server.link.log(Level::Info, &view.created());
    view
}

/// The views gopls would have of `folders` with the files that are
/// open: its `selectViewDefs`. The views of the folders come first,
/// one of each in order, and then a view of each open file that they
/// do not build.
fn chosen<W>(server: &Server<W>, folders: &[Arc<Folder>]) -> Vec<Definition> {
    let listed: Vec<&Folder> = folders.iter().map(|folder| &**folder).collect();
    let workspace = Workspace {
        source: &server.session,
        build: &server.build,
        folders: &listed,
    };
    // The open files are in the order of their URIs, as gopls sorts
    // them after a change. When the folders change gopls takes them
    // in the order of a Go map, which only matters for two open files
    // that each want a view of their own.
    let open: Vec<&str> = server.session.open().map(|(uri, _)| uri).collect();
    workspace.select(&open)
}

/// Makes the views of the session anew, for the folders `folders` and
/// the files that are open, in place of those it has: gopls's
/// `UpdateFolders`. The views get new numbers, and what gopls
/// remembers of the old ones stays: a file it found a view for is a
/// file of a view that went.
pub fn renew<W: Write>(server: &mut Server<W>, folders: Vec<Folder>) {
    let folders: Vec<Arc<Folder>> = folders.into_iter().map(Arc::new).collect();
    let definitions = chosen(server, &folders);
    let mut views = Vec::with_capacity(definitions.len());
    for definition in definitions {
        if let Some(folder) = folders.get(definition.folder) {
            views.push(made(server, Arc::clone(folder), definition));
        }
    }
    server.views = views;
}

/// Works out the views anew after the files that are open changed,
/// keeping each view whose folder and definition stay, making one for
/// each that is new and dropping the rest: the part of gopls's
/// `DidModifyFiles` that `checkViews` guards. The folders are those
/// of the views, each once, in the order of the views. A view that
/// goes is left to the diagnosis under way. It returns the places of
/// the views it made, whose packages gopls asks for at once.
pub fn regroup<W: Write>(server: &mut Server<W>) -> Vec<usize> {
    let mut folders: Vec<Arc<Folder>> = Vec::new();
    for view in &server.views {
        if !folders
            .iter()
            .any(|folder| Arc::ptr_eq(folder, &view.folder))
        {
            folders.push(Arc::clone(&view.folder));
        }
    }
    let definitions = chosen(server, &folders);
    let mut old: Vec<Option<View>> = mem::take(&mut server.views).into_iter().map(Some).collect();
    let mut views = Vec::with_capacity(definitions.len());
    let mut new = Vec::new();
    for mut definition in definitions {
        let Some(folder) = folders.get(definition.folder) else {
            continue;
        };
        // A view here knows its folder by itself, not by a place.
        definition.folder = 0;
        let same = |view: &View| Arc::ptr_eq(&view.folder, folder) && view.definition == definition;
        let kept = old.iter_mut().find(|view| view.as_ref().is_some_and(same));
        let view = kept.and_then(Option::take).unwrap_or_else(|| {
            new.push(views.len());
            made(server, Arc::clone(folder), definition)
        });
        views.push(view);
    }
    server.views = views;
    for view in old.into_iter().flatten() {
        // gopls diagnoses a view that goes to the end, if it has begun.
        round::outlive(server, view);
    }
    new
}

/// A release of Go that gopls warns about: its number after `1.`, the
/// release of gopls that drops it, and the last one that takes it.
type Aged = (i64, &'static str, &'static str);

/// The releases of Go that gopls warns about, in order: each with the
/// release of gopls that drops it, if one will, and the last release
/// of gopls that takes it without a warning. gopls's
/// `goversion.Supported`.
const AGEING: [Aged; 7] = [
    (12, "", "v0.7.5"),
    (15, "", "v0.9.5"),
    (16, "", "v0.11.0"),
    (17, "", "v0.11.0"),
    (18, "", "v0.14.2"),
    (19, "v0.17.0", "v0.15.3"),
    (20, "v0.17.0", "v0.15.3"),
];

/// Shows the user what gopls thinks of the oldest release of Go among
/// the views, if it is one that gopls drops or has dropped: gopls's
/// `checkViewGoVersions` after `initialized`.
pub fn check_go_versions<W: Write>(server: &Server<W>) {
    let versions = server.views.iter().map(|view| view.folder.env.go_version);
    // gopls starts from the release it is built with, which is newer
    // than every release it has words for.
    let Some(oldest) = versions.min() else {
        return;
    };
    let aged = AGEING.iter().find(|&&(release, ..)| oldest <= release);
    let Some(&(_, drops, last)) = aged.filter(|_| oldest >= 0) else {
        return;
    };
    let (level, fate) = if drops.is_empty() {
        let fate = "which is not supported by this version of gopls".to_owned();
        (Level::Error, fate)
    } else {
        let fate = format!("which will be unsupported by gopls {drops}");
        (Level::Warning, fate)
    };
    let newest = AGEING.last().map_or(0, |&(release, ..)| release + 1);
    let text = format!(
        concat!(
            "Found Go version 1.{}, {}. Please upgrade to Go 1.{} or later and reinstall ",
            "gopls. If you can't upgrade and want this message to go away, please install ",
            "gopls {}. See https://go.dev/s/gopls-support-policy for more details.",
        ),
        oldest, fate, newest, last,
    );
    server.link.show(level, &text);
}

#[cfg(test)]
mod tests {
    use super::roots;
    use crate::views::{Definition, GoEnv, ViewType};

    /// The `go.mod` files of a view, the `GOPATH`, and the directories
    /// below which files are left out.
    type Case = (
        &'static [&'static str],
        &'static str,
        &'static [&'static str],
    );

    #[test]
    fn files_are_left_out_below_the_modules_and_their_cache_or_else_the_gopath() {
        let env = |gopath: &str| GoEnv {
            gomodcache: "/cache/./mod".into(),
            gopath: gopath.into(),
            ..GoEnv::default()
        };
        let definition = |gomods: &[&str]| Definition {
            folder: 0,
            kind: ViewType::GoMod,
            root: String::new(),
            gomod: String::new(),
            gowork: String::new(),
            modules: Ok(gomods.iter().map(|&gomod| gomod.to_owned()).collect()),
            port: None,
            gowork_off: false,
        };
        let table: [Case; 3] = [
            (
                &["file:///w/a/go.mod", "file:///w/b/go.mod"],
                "/gp",
                &["/cache/mod/", "/w/a/", "/w/b/"],
            ),
            (&[], "/gp:/other/", &["/gp/src/", "/other/src/"]),
            // Go splits no list out of nothing.
            (&[], "", &[]),
        ];
        for (gomods, gopath, wanted) in table {
            let roots = roots(&definition(gomods), &env(gopath));
            let roots: Vec<&str> = roots.iter().map(|root| &**root).collect();
            assert_eq!(roots, wanted, "{gomods:?} {gopath}");
        }
    }
}
