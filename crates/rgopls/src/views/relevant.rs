//! Which views a file may be in, and which of them builds it: gopls's
//! `RelevantViews` and `matchingView`.

use std::borrow::Borrow;

use protocol::uri_from_path;

use super::define::find_root;
use super::{
    Build, Definition, Source, ViewType, Workspace, constraint_file, in_dir, kind_of, path,
};
use crate::kind::Kind;

/// Adds `view` to `views` if its root is as long as theirs, and puts it
/// in their place if its root is longer: gopls's `pushView`.
fn push<V: Borrow<Definition>>(views: &mut Vec<usize>, all: &[V], view: usize) {
    let root = |view: usize| all.get(view).map_or(0, |view| view.borrow().root.len());
    let kept = views.first().map(|&first| root(first));
    if kept.is_none_or(|kept| root(view) >= kept) {
        if kept.is_some_and(|kept| root(view) > kept) {
            views.clear();
        }
        views.push(view);
    }
}

/// The system and the processor that `view` builds for.
fn port<'a, S>(workspace: &'a Workspace<'_, S>, view: &'a Definition) -> (&'a str, &'a str) {
    let of_folder = || {
        let env = workspace.folders.get(view.folder).map(|folder| &folder.env);
        env.map_or(("", ""), |env| (env.goos.as_str(), env.goarch.as_str()))
    };
    view.port.unwrap_or_else(of_folder)
}

/// The views among `views` that may have a package with the file `uri`:
/// see [`Workspace::relevant`].
pub(super) fn relevant<S, V>(source: &S, uri: &str, views: &[V]) -> Vec<usize>
where
    S: Source,
    V: Borrow<Definition>,
{
    if views.is_empty() {
        return Vec::new();
    }
    let dir_path = protocol::dir_path(uri).unwrap_or_default();
    let dir = uri_from_path(&dir_path);
    let gomod = find_root(source, &dir, "go.mod");
    let has_module = |view: &Definition| {
        let modules = view.modules.as_ref();
        modules.is_ok_and(|modules| modules.contains(&gomod))
    };
    let [mut driven, mut work, mut module, mut gopath, mut ad_hoc] = [const { Vec::new() }; 5];
    for (index, view) in views.iter().map(Borrow::borrow).enumerate() {
        let encloses = || in_dir(&path(&view.root), &dir_path);
        match view.kind {
            ViewType::GoPackagesDriver if encloses() => push(&mut driven, views, index),
            ViewType::GoWork if has_module(view) || uri == view.gowork => {
                push(&mut work, views, index);
            }
            ViewType::GoMod if has_module(view) => module.push(index),
            ViewType::Gopath if encloses() => push(&mut gopath, views, index),
            ViewType::AdHoc if view.root == dir => ad_hoc.push(index),
            ViewType::GoPackagesDriver
            | ViewType::GoWork
            | ViewType::GoMod
            | ViewType::Gopath
            | ViewType::AdHoc => {}
        }
    }
    let by_type = [work, module, gopath, driven, ad_hoc];
    let first = by_type.into_iter().find(|views| !views.is_empty());
    first.unwrap_or_default()
}

/// The first of the views `relevant` that builds the file `uri`, whose
/// text comes from `source`.
///
/// This is [`Workspace::matching`] for views that are kept apart from
/// their folders. `build` judges the build constraints of the file,
/// and `port_of` tells the system and the processor of a view by its
/// place.
pub fn matching<'p, S, P>(
    source: &S,
    build: &Build,
    uri: &str,
    relevant: &[usize],
    port_of: P,
) -> Option<usize>
where
    S: Source,
    P: Fn(usize) -> (&'p str, &'p str),
{
    let first = *relevant.first()?;
    let Ok(content) = source.read(uri) else {
        return Some(first);
    };
    let Some(kind) = kind_of(source, uri).and_then(Kind::built) else {
        return Some(first);
    };
    let kept = constraint_file(kind, &content);
    let mut judge = build.judge(&path(uri), &kept);
    let builds = |&&view: &&usize| {
        let (goos, goarch) = port_of(view);
        judge.is_for(goos, goarch)
    };
    relevant.iter().find(builds).copied()
}

/// The first of the views `relevant`, places among `views`, that
/// builds the file `uri`, with the ports of the views of `workspace`.
pub(super) fn matching_in<S: Source>(
    workspace: &Workspace<'_, S>,
    uri: &str,
    views: &[Definition],
    relevant: &[usize],
) -> Option<usize> {
    let port_of = |view: usize| {
        views
            .get(view)
            .map_or(("", ""), |view| port(workspace, view))
    };
    matching(workspace.source, workspace.build, uri, relevant, port_of)
}
