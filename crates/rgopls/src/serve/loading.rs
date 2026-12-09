//! The loads of a view: which packages gopls asks the `go` command
//! for, and what it logs of the answer. gopls's `Snapshot.load`, for
//! the packages of the whole view as `Snapshot.initialize` asks for
//! them and for the package of one file as `MetadataForFile` does,
//! with a command that fails or lists nothing. Reading the packages it
//! lists is not built.

use std::borrow::Cow;
use std::fs;
use std::io::Write;
use std::path::Path;

use gomodfile::File;

use super::client::Level;
use super::head;
use super::server::Server;
use super::view::View;
use crate::duration;
use crate::kind::{Built, Kind};
use crate::load::{self, Request, Unsaved};
use crate::oserror::path_error;
use crate::settings::{Flag, List};
use crate::views::{self, Source as _, ViewType};

/// Why gopls takes a load for failed when the command listed nothing.
const NOTHING: &str = "no packages returned";

/// What the `go` command is asked to list for `view`: the packages of
/// each of its modules whose `go.mod` file names a module, or else
/// those of its directory, and with any of them the package `builtin`.
/// In order, as gopls sorts them.
fn query<W>(server: &Server<W>, view: &View) -> Vec<String> {
    let mut query = Vec::new();
    let mut modules = false;
    for gomod in view.mod_files() {
        modules = true;
        let path = protocol::path_of(gomod).unwrap_or_default();
        let named = server.session.read(gomod).is_ok_and(|content| {
            File::parse(&path, &content).is_ok_and(|file| file.module.is_some())
        });
        if named && let Ok(dir) = protocol::dir_path(gomod) {
            query.push(format!("{dir}/..."));
        }
    }
    if !modules {
        let adhoc = view.definition.kind == ViewType::AdHoc;
        query.push(if adhoc { "./" } else { "./..." }.to_owned());
    }
    if !query.is_empty() {
        query.push("builtin".to_owned());
    }
    query.sort();
    query
}

/// The part of a file name that Go's `filepath.Ext` takes for its
/// extension, without the dot.
fn extension(name: &str) -> &str {
    name.rfind('.')
        .and_then(|dot| name.get(dot + 1..))
        .unwrap_or("")
}

/// Whether the directory `dir` or one below it has a file that ends in
/// one of `extensions`, looked for as Go's `filepath.WalkDir` walks.
///
/// # Errors
///
/// Go's error for the first thing that cannot be looked at, which
/// ends the walk.
fn has_templates(dir: &Path, extensions: &[String]) -> Result<bool, String> {
    let shown = dir.to_string_lossy();
    let mut names = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| path_error("open", &shown, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| path_error("readdirent", &shown, &error))?;
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        names.push((entry.file_name(), is_dir));
    }
    names.sort();
    for (name, is_dir) in names {
        let found = if is_dir {
            has_templates(&dir.join(&name), extensions)?
        } else {
            let ext = extension(&name.to_string_lossy()).to_owned();
            !ext.is_empty() && extensions.contains(&ext)
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Logs what of the first load of `view` is not built, if the view
/// asks for it: gopls looks for the template files of the folder
/// before it loads, and a driver lists packages in place of the `go`
/// command. A folder that cannot be searched is logged as gopls logs
/// it.
fn refuse<W: Write>(server: &Server<W>, view: &View) {
    let extensions = view.folder.settings.list(List::TEMPLATE_EXTENSIONS);
    if !extensions.is_empty() {
        let dir = view.dir();
        let found = match fs::symlink_metadata(&*dir) {
            Ok(_) => has_templates(Path::new(&*dir), extensions),
            Err(error) => Err(path_error("lstat", &dir, &error)),
        };
        let text = match found {
            Ok(false) => None,
            Ok(true) => Some("rgopls: template files in a folder are not built yet".to_owned()),
            Err(error) => Some(format!("searching for template files failed: {error}")),
        };
        if let Some(text) = text {
            server.link.log(Level::Error, &text);
        }
    }
    if !view.folder.env.driver.is_empty() {
        let text = "rgopls: a driver that lists packages is not built yet";
        server.link.log(Level::Error, text);
    }
}

/// The variables the `go` command gets for `view` on top of those of
/// the server, each with its value: the setting `env`, `GO111MODULE`
/// as the folder has it, and what the view itself sets. gopls's
/// `View.Env`.
fn env(view: &View) -> Vec<(String, String)> {
    let set = view.folder.settings.env().iter();
    let mut env: Vec<(String, String)> = set
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let modules = match &*view.folder.env.go111module {
        "" => "auto",
        chosen => chosen,
    };
    env.push(("GO111MODULE".to_owned(), modules.to_owned()));
    for pair in view.definition.env_overlay() {
        let (name, value) = pair.split_once('=').unwrap_or((&pair, ""));
        env.push((name.to_owned(), value.to_owned()));
    }
    env
}

/// The path of a file and its text.
type Text<'a> = (Cow<'a, str>, &'a [u8]);

/// The texts of the open files that are not what is on disk, each
/// behind the path of its file, in the order of the paths: what gopls
/// hands the `go` command with every load. Its `buildOverlays`.
fn unsaved<W>(server: &Server<W>) -> Vec<Text<'_>> {
    let mut texts = Vec::new();
    for (uri, open) in server.session.open() {
        // The decoder has read the URI as that of a file.
        let path = protocol::path_of(uri).unwrap_or_default();
        if !open.is_on_disk(&path) {
            texts.push((path, open.text()));
        }
    }
    texts.sort_unstable_by(|(one, _), (other, _)| one.cmp(other));
    texts
}

/// Asks the `go` command for `query` on behalf of `view`, as the load
/// with the number `id` and with `more` as further variables, and
/// logs how that went. It returns the error of the load, and nothing
/// when the command listed no package, which gopls takes for an
/// error of its own.
fn load<W: Write + Send>(
    server: &Server<W>,
    view: &View,
    id: u32,
    query: &[String],
    more: &[(&str, &str)],
) -> Option<String> {
    let link = &server.link;
    let settings = &view.folder.settings;
    let env = env(view);
    let env = env.iter().map(|(name, value)| (&**name, &**value));
    let env: Vec<(&str, &str)> = env.chain(more.iter().copied()).collect();
    let root = protocol::path_of(&view.definition.root).unwrap_or_default();
    let tell = |text: &str| link.log(Level::Info, text);
    let unsaved = unsaved(server);
    let unsaved: Vec<Unsaved<'_>> = unsaved
        .iter()
        .map(|(path, text)| (&**path, *text))
        .collect();
    let request = Request {
        host: &server.host,
        dir: &root,
        env: &env,
        build_flags: settings.list(List::BUILD_FLAGS),
        query,
        unsaved: &unsaved,
        tell: settings.flag(Flag::VERBOSE_OUTPUT).then_some(&tell),
        now: link.now,
    };
    let start = (link.now)();
    let mut listed = load::list(&request);
    if listed
        .as_ref()
        .is_ok_and(|out| !out.trim_ascii().is_empty())
    {
        // gopls reads the packages the command listed, and from here on
        // everything it says is about them.
        let text = "rgopls: packages that the go command lists are not built yet";
        link.log(Level::Error, text);
        listed = Ok(Vec::new());
    }
    let took = (link.now)().duration_since(start).unwrap_or_default();
    let took = duration::format(i64::try_from(took.as_nanos()).unwrap_or(i64::MAX));
    let labels = format!(
        "{}\n\tquery=[{}]\n\tpackages=0\n\tduration={took}",
        view.labels(),
        query.join(" "),
    );
    if let Err(error) = &listed {
        let text = format!("go/packages.Load #{id}: {error}{labels}");
        link.log(Level::Error, &text);
    } else {
        link.log(Level::Info, &format!("go/packages.Load #{id}{labels}"));
    }
    listed.err()
}

/// The error gopls makes of a load that failed with `error`, or that
/// listed nothing.
fn failure(error: Option<&str>) -> String {
    format!("packages.Load error: {}", error.unwrap_or(NOTHING))
}

/// Loads the packages of `view` as the load with the number `id`, and
/// returns why gopls has none of them: the error of the load, which
/// it logs. Nothing is returned for a view that has nothing to ask
/// the `go` command for.
pub fn workspace<W: Write + Send>(server: &Server<W>, view: &View, id: u32) -> Option<String> {
    refuse(server, view);
    let query = query(server, view);
    if query.is_empty() {
        return None;
    }
    let failure = failure(load(server, view, id, &query, &[]).as_deref());
    let text = format!("initial workspace load failed: {failure}");
    server.link.log(Level::Error, &text);
    Some(failure)
}

/// Asks the `go` command for the package of the file `uri` on behalf
/// of `view`, as the load with the number `id`, and logs why gopls
/// has none after it: the load of gopls's `MetadataForFile`. The
/// command is not asked about a file that cannot be read or that is
/// neither Go nor assembly. It is asked without the network.
pub fn file<W: Write + Send>(server: &Server<W>, view: &View, id: u32, uri: &str) {
    let built = views::kind_of(&server.session, uri).and_then(Kind::built);
    let Some((kind, content)) = built.zip(server.session.read(uri).ok()) else {
        return;
    };
    // The decoder has read the URI as that of a file.
    let path = protocol::path_of(uri).unwrap_or_default();
    let tags = view.folder.settings.list(List::STANDALONE_TAGS);
    let alone = kind == Built::Go && head::is_standalone(&content, tags);
    let query = if alone {
        path.into_owned()
    } else {
        format!("file={path}")
    };
    // gopls logs every failure but that of a command that listed
    // nothing.
    if let Some(error) = load(server, view, id, &[query], &[("GOPROXY", "off")]) {
        let text = format!("MetadataForFile: {}", failure(Some(&error)));
        server.link.log(Level::Error, &text);
    }
}
