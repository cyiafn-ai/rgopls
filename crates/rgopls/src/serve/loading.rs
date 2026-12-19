//! The loads of a view: which packages gopls asks the `go` command
//! for, and what it logs of the answer. gopls's `Snapshot.load`, for
//! the packages of the whole view as `Snapshot.initialize` asks for
//! them, for the package of one file as `MetadataForFile` does and
//! for the packages a change made stale as `reloadWorkspace` does,
//! and what the load leaves for the view (`packages::land`).

use std::borrow::Cow;
use std::fs;
use std::io::Write;
use std::path::Path;

use gomodfile::File;

use super::client::Level;
use super::constrained;
use super::packages::{self, Asked, Landed, Stopped};
use super::server::Server;
use super::view::View;
use crate::duration;
use crate::kind::{Built, Kind};
use crate::load::{self, Native, Request, Unsaved};
use crate::metadata::PkgPath;
use crate::oserror::path_error;
use crate::settings::{Flag, List};
use crate::views::{self, Source as _, ViewType};

/// What the `go` command is asked to list for a view.
#[derive(Default)]
struct Ask {
    /// The patterns, in order, as gopls sorts them.
    query: Vec<String>,
    /// Those of them that ask for a whole module, each with the path
    /// of the module.
    modules: Vec<(String, String)>,
}

/// What the `go` command is asked to list for `view`: the packages of
/// each of its modules whose `go.mod` file names a module, or else
/// those of its directory, and with any of them the package `builtin`.
fn query<W>(server: &Server<W>, view: &View) -> Ask {
    let mut ask = Ask::default();
    let mut modules = false;
    for gomod in view.mod_files() {
        modules = true;
        let path = protocol::path_of(gomod).unwrap_or_default();
        let named = server.session.read(gomod).ok().and_then(|content| {
            let file = File::parse(&path, &content).ok()?;
            let module = file.syntax.text(file.module?.value);
            Some(String::from_utf8_lossy(module).into_owned())
        });
        if let (Some(module), Ok(dir)) = (named, protocol::dir_path(gomod)) {
            let query = format!("{dir}/...");
            ask.modules.push((query.clone(), module));
            ask.query.push(query);
        }
    }
    if !modules {
        let adhoc = view.definition.kind == ViewType::AdHoc;
        ask.query
            .push(if adhoc { "./" } else { "./..." }.to_owned());
    }
    if !ask.query.is_empty() {
        ask.query.push("builtin".to_owned());
    }
    ask.query.sort();
    ask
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
            let name = name.to_string_lossy();
            let ext = gopath::ext(&name).strip_prefix('.').unwrap_or_default();
            !ext.is_empty() && extensions.iter().any(|known| known == ext)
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
/// the server, each with its value: those of [`env_of_folder`] and
/// what the view itself sets. gopls's `View.Env`.
fn env(view: &View) -> Vec<(String, String)> {
    let mut env = env_of_folder(view);
    for pair in view.definition.env_overlay() {
        let (name, value) = pair.split_once('=').unwrap_or((&pair, ""));
        env.push((name.to_owned(), value.to_owned()));
    }
    env
}

/// The variables the `go` command gets for the folder of `view` on
/// top of those of the server, each with its value: the setting `env`
/// and `GO111MODULE` as the folder has it, else `auto` (gopls's
/// `adjustedGO111MODULE`).
pub(super) fn env_of_folder(view: &View) -> Vec<(String, String)> {
    let set = view.folder.settings.env().iter();
    let mut env: Vec<(String, String)> = set
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let modules = match &*view.folder.env.go111module {
        "" => "auto",
        chosen => chosen,
    };
    env.push(("GO111MODULE".to_owned(), modules.to_owned()));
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
/// `asked` and with `more` as further variables, logs how that went,
/// and returns what the load leaves for the view.
fn load<W: Write + Send>(
    server: &Server<W>,
    view: &View,
    asked: &Asked<'_>,
    query: &[String],
    more: &[(&str, &str)],
) -> Landed {
    let link = &server.link;
    let settings = &view.folder.settings;
    let env = env(view);
    let env = env.iter().map(|(name, value)| (&**name, &**value));
    let own: Vec<(&str, &str)> = env.collect();
    let root = protocol::path_of(&view.definition.root).unwrap_or_default();
    let native = view
        .native
        .get_or_init(|| Native::probe(&server.host, &root, &own, &view.folder.env));
    let env: Vec<(&str, &str)> = own.iter().copied().chain(more.iter().copied()).collect();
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
        native: native.as_ref(),
    };
    let start = (link.now)();
    let listed = load::list(&request);
    let took = (link.now)().duration_since(start).unwrap_or_default();
    let took = duration::format(i64::try_from(took.as_nanos()).unwrap_or(i64::MAX));
    // gopls counts the packages that were asked for.
    let count = listed.as_ref().map_or(0, |loaded| loaded.roots.len());
    let labels = format!(
        "{}\n\tquery=[{}]\n\tpackages={count}\n\tduration={took}",
        view.labels(),
        query.join(" "),
    );
    let id = asked.id;
    match listed {
        Err(error) => {
            let text = format!("go/packages.Load #{id}: {error}{labels}");
            link.log(Level::Error, &text);
            Landed::failed(format!("packages.Load error: {error}"))
        }
        Ok(loaded) => {
            link.log(Level::Info, &format!("go/packages.Load #{id}{labels}"));
            packages::land(server, view, &loaded, asked)
        }
    }
}

/// Loads the packages of `view` as the load with the number `id`,
/// and returns what the load leaves for the view, with the error
/// gopls logs when it fails. Nothing is returned for a view that has
/// nothing to ask the `go` command for.
pub fn workspace<W: Write + Send>(server: &Server<W>, view: &View, id: u32) -> Option<Landed> {
    refuse(server, view);
    let ask = query(server, view);
    if ask.query.is_empty() {
        return None;
    }
    let asked = Asked {
        id,
        standalone: false,
        modules: &ask.modules,
    };
    let landed = load(server, view, &asked, &ask.query, &[]);
    if let Some(error) = &landed.error {
        let text = format!("initial workspace load failed: {}", error.text());
        server.link.log(Level::Error, &text);
    }
    Some(landed)
}

/// Asks the `go` command for the package of the file `uri` on behalf
/// of `view`, as the load with the number `id`, logs why the load
/// failed if it did, and returns what it leaves for the view: the
/// load of gopls's `MetadataForFile`. The command is not asked about
/// a file that cannot be read or that is neither Go nor assembly. It
/// is asked without the network.
pub fn file<W: Write + Send>(server: &Server<W>, view: &View, id: u32, uri: &str) -> Landed {
    let built = views::kind_of(&server.session, uri).and_then(Kind::built);
    let Some((kind, content)) = built.zip(server.session.read(uri).ok()) else {
        return Landed::default();
    };
    // The decoder has read the URI as that of a file.
    let path = protocol::path_of(uri).unwrap_or_default();
    let tags = view.folder.settings.list(List::STANDALONE_TAGS);
    let alone = kind == Built::Go && constrained::is_standalone(&content, tags);
    let query = if alone {
        path.into_owned()
    } else {
        format!("file={path}")
    };
    let asked = Asked {
        id,
        standalone: alone,
        modules: &[],
    };
    let landed = load(server, view, &asked, &[query], &[("GOPROXY", "off")]);
    // gopls logs every failure but that of a command that listed
    // nothing.
    if let Some(error) = landed
        .error
        .as_ref()
        .filter(|error| !matches!(error, Stopped::Nothing))
    {
        let text = format!("MetadataForFile: {}", error.text());
        server.link.log(Level::Error, &text);
    }
    landed
}

/// Asks the `go` command again for the packages with the paths
/// `paths` on behalf of `view`, as the load with the number `id`,
/// logs why the load failed if it did, and returns what it leaves for
/// the view: the load of gopls's `reloadWorkspace`. A view of one
/// directory asks for the directory in place of the paths. The
/// command is asked without the network.
pub fn again<W: Write + Send>(
    server: &Server<W>,
    view: &View,
    id: u32,
    paths: &[PkgPath],
) -> Landed {
    let mut query: Vec<String> = if view.definition.kind == ViewType::AdHoc {
        vec!["./".to_owned()]
    } else {
        paths.iter().map(|path| path.as_str().to_owned()).collect()
    };
    query.sort();
    let asked = Asked {
        id,
        standalone: false,
        modules: &[],
    };
    let landed = load(server, view, &asked, &query, &[("GOPROXY", "off")]);
    if let Some(error) = &landed.error {
        let text = format!("reloading workspace: {}{}", error.text(), view.labels());
        server.link.log(Level::Error, &text);
    }
    landed
}
