//! What a change to the files does to the views: gopls's
//! `Session.DidModifyFiles` behind the overlays, and the part of
//! `Snapshot.clone` that decides whether a view asks the `go` command
//! again. Every view gets a new snapshot with every change. A view is
//! diagnosed after a change when it is the best view of a changed
//! file, when a changed file may have another package now, when one
//! of the files that say what it works on changed, and when the set
//! of open files changed.

use std::io::Write;

use super::client::Level;
use super::head::{self, Head, Marks};
use super::server::Server;
use super::session::{self, Action, Modification};
use super::view::View;
use crate::views::{self, Definition, Folder, Workspace};

/// The views to diagnose after a change, by their numbers, each with
/// the URIs of the changed files it is the best view of: the changed
/// files of gopls's two-phase diagnosis.
pub type Turns = Vec<(u32, Vec<Box<str>>)>;

/// The view that gopls takes a change to the file `uri` to, by its
/// place: the first of the views that may hold the file that also
/// builds it, or else the first that may hold it. gopls looks once
/// for each URI as it is written and remembers the answer, also when
/// it is none: its `viewOfLocked`.
pub fn best<W>(server: &mut Server<W>, uri: &str) -> Option<usize> {
    let place_of = |server: &Server<W>, id| server.views.iter().position(|view| view.id == id);
    if let Some(known) = server.session.sought(uri) {
        let id = (*known)?;
        return place_of(server, id);
    }
    let definitions: Vec<&Definition> = server.views.iter().map(|view| &view.definition).collect();
    let relevant = views::relevant(&server.session, uri, &definitions);
    let port_of = |place: usize| server.views.get(place).map_or(("", ""), View::port);
    let matching = views::matching(&server.session, &server.build, uri, &relevant, port_of);
    let found = matching.or_else(|| relevant.first().copied());
    let id = found.and_then(|place| server.views.get(place).map(|view| view.id));
    server.session.remember(uri, id);
    found
}

/// Whether gopls would have other views than it has for the files
/// that are open now: its `selectViewDefs` gives another list than
/// the views are of.
fn regrouped<W>(server: &Server<W>) -> bool {
    let folders: Vec<&Folder> = server.views.iter().map(|view| &view.folder).collect();
    let workspace = Workspace {
        source: &server.session,
        build: &server.build,
        folders: &folders,
    };
    // The open files are in the order of their URIs, as gopls sorts
    // them.
    let open: Vec<&str> = server.session.open().map(|(uri, _)| uri).collect();
    let mut wanted = workspace.select(&open);
    // A view here knows its folder by itself, not by a place.
    for definition in &mut wanted {
        definition.folder = 0;
    }
    let have = server.views.iter().map(|view| &view.definition);
    wanted.len() != server.views.len() || wanted.iter().zip(have).any(|(new, old)| new != old)
}

/// A file as the views knew it before a change: its head and the
/// comments the `go` command reads if it was there, and whether its
/// text was what the disk held.
struct Was {
    seen: Option<(Head, Marks)>,
    on_disk: bool,
}

/// The file `uri` read from disk as a Go file, if it can be read.
fn on_disk(uri: &str) -> Option<(Head, Marks)> {
    let path = protocol::path_of(uri).ok()?;
    let text = session::read(&path).ok()?;
    Some((Head::of(&text), head::marks(&text)))
}

/// Whether the name of the file `uri` is one that a load depends on.
fn decides_load(uri: &str) -> bool {
    session::is_named(uri, &["go.mod", "go.sum", "go.work.sum"])
}

/// How the views knew the file of `change` before it is made. gopls
/// keeps the last state of every file a view has read, and a view
/// reads every file that changes or that something is said of.
fn was<W>(server: &mut Server<W>, change: &Modification<'_>) -> Was {
    let uri = change.uri;
    let path = protocol::path_of(uri).unwrap_or_default();
    let open = server.session.overlay(uri);
    let on_disk = open.is_none_or(|open| !decides_load(uri) || open.is_on_disk(&path));
    // Only what a Go file says of its package is compared, and a text
    // that stays as it is says the same.
    let compared = path.ends_with(".go") && !matches!(change.action, Action::Save(_));
    let seen = if !compared {
        None
    } else if open.is_some() {
        server.session.part_with(uri)
    } else if server.told.contains_key(uri) {
        self::on_disk(uri)
    } else {
        None
    };
    Was { seen, on_disk }
}

/// What a change did to one file, for the views.
#[derive(Clone, Copy, Default)]
struct Effect {
    /// The file may have another package or other imports now, so
    /// that the `go` command may have another answer about it.
    regroups: bool,
    /// The file is one a load depends on and changed on disk, as far
    /// as gopls can tell: its `changedOnDisk`.
    on_disk: bool,
}

/// What `change`, which is made, did to its file, which the views
/// knew as `was` before.
fn effect<W>(server: &Server<W>, change: &Modification<'_>, was: &Was) -> Effect {
    let uri = change.uri;
    let path = protocol::path_of(uri).unwrap_or_default();
    let open = server.session.overlay(uri);
    let mut effect = Effect::default();
    if path.ends_with(".go") && !matches!(change.action, Action::Save(_)) {
        let disk = if open.is_none() { on_disk(uri) } else { None };
        let now = match (open, &disk) {
            (Some(open), _) => Some((open.head(), open.marks().as_slice())),
            (None, Some((head, marks))) => Some((head, marks.as_slice())),
            (None, None) => None,
        };
        let before = was
            .seen
            .as_ref()
            .map(|(head, marks)| (head, marks.as_slice()));
        effect.regroups = head::regroups(before, now);
    }
    if decides_load(uri) {
        // A file on disk is what the disk holds. gopls tells one
        // state of it from another by its text, which is not kept
        // here: a file that is not open counts as changed.
        let now = open.is_none_or(|open| open.is_on_disk(&path));
        let moved = matches!(change.action, Action::OnDisk) && open.is_none();
        effect.on_disk = now && (!was.on_disk || moved);
    }
    effect
}

/// Whether the load of `view` depends on the file `uri`, which is
/// named as such a file: one of the `go.mod` files of the view, the
/// `go.sum` file beside one, or the `go.work.sum` file beside its
/// `go.work` file.
fn loads_by(view: &View, uri: &str) -> bool {
    let dir_of = |file: &str| file.rsplit_once('/').map(|(dir, _)| dir.len() + 1);
    // The directory with its slash, and then the name alone.
    let beside = |name: &str, other: &str| {
        let dir = dir_of(other).and_then(|dir| other.get(..dir));
        !other.is_empty() && uri.strip_suffix(name) == dir
    };
    view.mod_files()
        .any(|gomod| gomod == uri || beside("go.sum", gomod))
        || beside("go.work.sum", &view.definition.gowork)
}

/// Takes in `changes` to the files, and returns the views to diagnose
/// after them: gopls's `Session.DidModifyFiles`.
///
/// # Errors
///
/// gopls's error for the first change that does not fit the files that
/// are open. The changes before it stay made, and no view sees any.
pub fn apply<W: Write>(
    server: &mut Server<W>,
    changes: &mut [Modification<'_>],
) -> Result<Turns, String> {
    let before: Vec<Was> = changes.iter().map(|change| was(server, change)).collect();
    let regroup = server.session.modify(changes)?;
    if regroup {
        if !server.views.is_empty() && regrouped(server) {
            // gopls would make a view for an open file that the views
            // of the folders do not build, and drop one no file needs.
            let text = "rgopls: views made for open files are not built yet";
            server.link.log(Level::Error, text);
        }
        // With its views anew gopls forgets which it looked for.
        server.session.forget();
    }
    let mut turns = Turns::new();
    for change in &*changes {
        let Some(place) = best(server, change.uri) else {
            continue;
        };
        let Some(id) = server.views.get(place).map(|view| view.id) else {
            continue;
        };
        match turns.iter_mut().find(|(view, _)| *view == id) {
            Some((_, uris)) => uris.push(change.uri.into()),
            None => turns.push((id, vec![change.uri.into()])),
        }
    }
    let effects = changes.iter().zip(&before);
    let effects: Vec<Effect> = effects
        .map(|(change, was)| effect(server, change, was))
        .collect();
    for view in &mut server.views {
        view.snapshot += 1;
        let mut needs = regroup;
        for (change, effect) in changes.iter().zip(&effects) {
            let uri = change.uri;
            // The view knows the file from now on.
            view.read.insert(uri.into());
            if effect.regroups {
                view.unloadable.remove(uri);
            }
            if effect.on_disk && loads_by(view, uri) {
                // The packages are asked for anew, and so is every
                // file that had none.
                view.loaded = false;
                view.unloadable.clear();
                needs = true;
            }
            needs |= effect.regroups || view.parses(uri);
        }
        if needs && !turns.iter().any(|(id, _)| *id == view.id) {
            turns.push((view.id, Vec::new()));
        }
    }
    Ok(turns)
}
