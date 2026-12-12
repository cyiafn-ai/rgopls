//! What a change to the files does to the views: gopls's
//! `Session.DidModifyFiles` behind the overlays, and the part of
//! `Snapshot.clone` that decides whether a view asks the `go` command
//! again. Every view gets a new snapshot with every change. A view is
//! diagnosed after a change when it is the best view of a changed
//! file, when a changed file may have another package now, when one
//! of the files that say what it works on changed, and when the set
//! of open files changed.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;

use super::client::Level;
use super::diagnose;
use super::head::{self, Head, Marks, Regroup, Regrouped};
use super::overlay::{Action, Modification, Overlay};
use super::packages;
use super::server::Server;
use super::session;
use super::view::{self, View};
use crate::metadata::Id;
use crate::settings::List;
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
/// comments the `go` command reads if it was there, whether its
/// text was what the disk held, and whether it was there at all,
/// open or on disk.
struct Was {
    seen: Option<(Head, Marks)>,
    on_disk: bool,
    there: bool,
}

/// Whether the disk holds a file at `path`. Go opens a directory and
/// then fails to read it.
fn holds(path: &str) -> bool {
    let found = File::open(path).and_then(|file| file.metadata());
    found.is_ok_and(|found| !found.is_dir())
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

/// Whether gopls has read the file `uri` for a view: something was
/// said of it, a load found it in a package, or a view was asked
/// about it.
fn known<W>(server: &Server<W>, uri: &str) -> bool {
    let reads =
        |view: &View| view.read.contains(uri) || view.packages.graph.for_file(uri).next().is_some();
    server.told.contains_key(uri) || server.views.iter().any(reads)
}

/// How the views knew the file of `change` before it is made. gopls
/// keeps the last state of every file a view has read, and a view
/// reads every file that changes or that something is said of.
fn was<W>(server: &mut Server<W>, change: &Modification<'_>) -> Was {
    let uri = change.uri;
    let path = protocol::path_of(uri).unwrap_or_default();
    let open = server.session.overlay(uri);
    // A file that is closed gives way to the one on disk, and gopls
    // compares the two by their texts, whatever the editor saved.
    let closes = matches!(change.action, Action::Close);
    let same = |open: &Overlay| {
        if closes {
            open.equals(&path)
        } else {
            open.is_on_disk(&path)
        }
    };
    let on_disk = open.is_none_or(|open| !decides_load(uri) || same(open));
    // Only what a Go file says of its package is compared, and a text
    // that stays as it is says the same.
    let compared = path.ends_with(".go") && !matches!(change.action, Action::Save(_));
    let there = open.is_some() || holds(&path);
    let seen = if !compared {
        None
    } else if open.is_some() {
        server.session.part_with(uri)
    } else if known(server, uri) {
        self::on_disk(uri)
    } else {
        None
    };
    Was {
        seen,
        on_disk,
        there,
    }
}

/// Whether a file is there for a view to read after a change: open,
/// or on disk.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Presence {
    /// As it was before.
    #[default]
    There,
    /// It was neither before: whatever a view read of it, the file is
    /// new to the view.
    Came,
    /// Neither: a view forgets the file.
    Gone,
}

/// Whether a file that a load depends on changed on disk, as far as
/// gopls can tell: its `changedOnDisk`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OnDisk {
    /// It did not: its text is not what the disk holds.
    #[default]
    Apart,
    /// It did: its text is what the disk holds and was not before.
    Changed,
    /// Its text is what the disk holds, as before. That is a change
    /// for a view the file is new to.
    Held,
}

/// What a change did to one file, for the views.
#[derive(Clone, Copy, Default)]
struct Effect {
    /// Whether the file may have another package or other imports
    /// now, so that the `go` command may have another answer about
    /// it.
    regrouped: Regrouped,
    /// What the change did to the file on disk, if a load depends on
    /// the file.
    on_disk: OnDisk,
    /// Whether the file is there, and was.
    presence: Presence,
}

/// What `change`, which is made, did to its file, which the views
/// knew as `was` before.
fn effect<W>(server: &Server<W>, change: &Modification<'_>, was: &Was) -> Effect {
    let uri = change.uri;
    let path = protocol::path_of(uri).unwrap_or_default();
    let open = server.session.overlay(uri);
    let mut effect = Effect::default();
    if open.is_none() && !holds(&path) {
        effect.presence = Presence::Gone;
    } else if !was.there {
        effect.presence = Presence::Came;
    }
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
        effect.regrouped = head::regrouped(before, now);
    }
    if decides_load(uri) {
        // A file on disk is what the disk holds. gopls tells one
        // state of it from another by its text, which is not kept
        // here: a file that is not open counts as changed.
        let now = open.is_none_or(|open| open.is_on_disk(&path));
        let moved = matches!(change.action, Action::OnDisk) && open.is_none();
        effect.on_disk = match (now, !was.on_disk || moved) {
            (false, _) => OnDisk::Apart,
            (true, true) => OnDisk::Changed,
            (true, false) => OnDisk::Held,
        };
    }
    effect
}

/// Whether the file `uri` is the `go.work.sum` file that gopls takes
/// for the one beside the `go.work` file `gowork`. gopls compares the
/// directory of the sums, with the slash that ends it, with the
/// directory of the `go.work` file, without one: the two are the
/// same for files in the root alone.
fn sums_work(uri: &str, gowork: &str) -> bool {
    uri == "file:///go.work.sum" && gowork == "file:///go.work"
}

/// Whether the load of `view` depends on the file `uri`, which is
/// named as such a file: one of the `go.mod` files of the view, the
/// `go.sum` file beside one, or the `go.work.sum` file that gopls
/// takes for the one of its `go.work` file.
fn loads_by(view: &View, uri: &str) -> bool {
    // The directory with its slash, and then the name alone.
    let sums = |gomod: &str| {
        let dir = gomod
            .rsplit_once('/')
            .and_then(|(dir, _)| gomod.get(..=dir.len()));
        uri.strip_suffix("go.sum") == dir
    };
    view.mod_files().any(|gomod| gomod == uri || sums(gomod))
        || sums_work(uri, &view.definition.gowork)
}

/// What the URI of a file ends with that says which modules a
/// `vendor` directory holds. gopls asks every view for its packages
/// anew after any change to such a file, also one that is only opened.
const VENDORED: &str = "/vendor/modules.txt";

/// Whether the file `uri` is new to `view` with a change that did
/// `effect` to it: it is there, and the view has not read it or it
/// was not there before. gopls keeps what a view read of a file that
/// is not there, and takes the file for new all the same.
fn is_new(view: &View, uri: &str, effect: Effect) -> bool {
    match effect.presence {
        Presence::Gone => false,
        Presence::Came => true,
        Presence::There => !(view.read.contains(uri) || view.parses(uri)),
    }
}

/// Whether gopls asks `view` for all its packages anew after a change
/// that did `effect` to the file `uri`. Called before the view takes
/// the change in.
fn reloads(view: &View, uri: &str, effect: Effect) -> bool {
    let changed = match effect.on_disk {
        OnDisk::Apart => false,
        OnDisk::Changed => true,
        OnDisk::Held => is_new(view, uri, effect),
    };
    (changed && loads_by(view, uri)) || uri.ends_with(VENDORED)
}

/// The packages gopls drops from the graph of `view` after `changes`,
/// which did `effects` to their files, to ask the `go` command for
/// them again: the part of its `Snapshot.clone` that finds the
/// packages a change makes stale. All of them are when the view is
/// asked for its packages anew. Else those of a file that may have
/// another package or other imports now, and those beside it. A file
/// that may have lost an import can mend any package with an error,
/// and a file that is new to the view any package that lacks an
/// import.
fn stale(view: &View, changes: &[Modification<'_>], effects: &[Effect]) -> BTreeSet<Id> {
    let packages = &view.packages;
    let mut hit = BTreeSet::new();
    if packages.graph.packages().is_empty() {
        return hit;
    }
    let (mut came, mut unimports) = (false, false);
    for (change, effect) in changes.iter().zip(effects) {
        let (uri, shift) = (change.uri, effect.regrouped.how);
        if reloads(view, uri, *effect) {
            let all = packages.graph.packages().iter();
            return all.map(|package| package.id.clone()).collect();
        }
        packages.hit_by(uri, shift, &mut hit);
        came |= shift == Regroup::Moves || is_new(view, uri, *effect);
        unimports |= effect.regrouped.unimports;
    }
    if unimports {
        hit.extend(packages.with_errors().cloned());
    }
    if came {
        hit.extend(packages.with_gaps().cloned());
    }
    hit
}

/// Gives `view` its next snapshot after `changes`, which did `effects`
/// to their files, and returns whether the view is to be diagnosed
/// for them: gopls's `invalidateViewLocked`.
fn invalidate(view: &mut View, changes: &[Modification<'_>], effects: &[Effect]) -> bool {
    view.snapshot += 1;
    let mut needs = false;
    for (change, effect) in changes.iter().zip(effects) {
        let uri = change.uri;
        let reloads = reloads(view, uri, *effect);
        // The view knows the file from now on, if it is there.
        if effect.presence == Presence::Gone {
            view.read.remove(uri);
        } else {
            view.read.insert(uri.into());
        }
        let regroups = effect.regrouped.how != Regroup::Stays;
        if regroups {
            view.unloadable.remove(uri);
        }
        if reloads {
            // The packages are asked for anew, and so is every file
            // that had none.
            view.loaded = false;
            view.unloadable.clear();
            needs = true;
        }
        needs |= regroups || view.parses(uri);
    }
    needs
}

/// Says what gopls would do after `changes` that is not built: a
/// saved file that the setting `workspaceFiles` of a view may name
/// makes gopls ask that view for its packages anew.
fn not_built<W: Write>(server: &Server<W>, changes: &[Modification<'_>]) {
    let saved = |change: &Modification<'_>| matches!(change.action, Action::Save(_));
    let named = |view: &View| !view.folder.settings.list(List::WORKSPACE_FILES).is_empty();
    if changes.iter().any(saved) && server.views.iter().any(named) {
        let text = "rgopls: saved files in a view with workspaceFiles are not built yet";
        server.link.log(Level::Error, text);
    }
}

/// Takes in `changes` to the files, and returns the views to diagnose
/// after them: gopls's `Session.DidModifyFiles`.
///
/// # Errors
///
/// gopls's error for the first change that does not fit the files that
/// are open. The changes before it stay made, and no view sees any.
pub fn apply<W: Write + Send>(
    server: &mut Server<W>,
    changes: &mut [Modification<'_>],
) -> Result<Turns, String> {
    let before: Vec<Was> = changes.iter().map(|change| was(server, change)).collect();
    let fits = |change: &Modification<'_>| server.session.refused(change).is_none();
    if changes.iter().all(fits) {
        // gopls takes no change into a view whose packages it has yet
        // to ask for: it asks first, for the files as they were.
        for place in 0..server.views.len() {
            diagnose::await_initialized(server, place);
        }
    }
    let regroup = server.session.modify(changes)?;
    if regroup {
        if !server.views.is_empty() && regrouped(server) {
            // gopls would make a view for an open file that the views
            // of the folders do not build, and drop one no file needs.
            server.link.log(Level::Error, view::FOR_FILES);
        }
        // With its views anew gopls forgets which it looked for.
        server.session.forget();
    }
    not_built(server, changes);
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
    let opens =
        |change: &Modification<'_>| matches!(change.action, Action::Open(..) | Action::Close);
    let opened = changes.iter().any(opens);
    for view in &mut server.views {
        let stale = stale(view, changes, &effects);
        let needs = invalidate(view, changes, &effects);
        let lost = view.packages.lose(&stale);
        // gopls also diagnoses a view that lost packages. A change
        // that loses some is one of the other two here.
        if (needs || regroup) && !turns.iter().any(|(id, _)| *id == view.id) {
            turns.push((view.id, Vec::new()));
        }
        if opened || lost {
            // An open file makes its packages the user's own.
            packages::reckon(&server.session, view);
        }
    }
    Ok(turns)
}

#[cfg(test)]
mod tests {
    use super::sums_work;

    #[test]
    fn the_sums_of_a_workspace_count_in_the_root_alone() {
        let cases = [
            ("file:///go.work.sum", "file:///go.work", true),
            ("file:///w/go.work.sum", "file:///w/go.work", false),
            ("file:///go.work.sum", "file:///w/go.work", false),
            ("file:///go.work.sum", "", false),
            ("file:///go.sum", "file:///go.work", false),
        ];
        for (uri, gowork, want) in cases {
            assert_eq!(sums_work(uri, gowork), want, "{uri} {gowork}");
        }
    }
}
