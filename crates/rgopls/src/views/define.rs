//! The view of a folder, or of a file in it: gopls's `defineView`.

use std::collections::BTreeSet;

use protocol::uri_from_path;

use super::table::PORTS;
use super::{
    Definition, Folder, GoEnv, Source, ViewType, Workspace, constraint_file, in_dir, kind_of,
    modules, path,
};
use crate::kind::Kind;
use crate::settings::Flag;

/// The URI of the file `name` in the directory `dir` or in the nearest
/// directory above it that has one, or nothing: gopls's
/// `findRootPattern`.
///
/// `dir` is a URI that `uri_from_path` wrote. For a rooted path that
/// path is clean, so the URI of a directory above it is the start of
/// `dir` up to a slash, and no path is cleaned or escaped again on the
/// way up. That was two thirds of the work of finding the views of an
/// open file.
pub(super) fn find_root<S: Source>(source: &S, dir: &str, name: &str) -> String {
    const SCHEME: usize = "file://".len();
    let path = path(dir);
    if !path.starts_with('/') {
        return find_on_drive(source, &path, name);
    }
    // Only the root ends in a slash.
    let mut above = dir.strip_suffix('/').unwrap_or(dir);
    loop {
        let uri = format!("{above}/{name}");
        if source.exists(&uri) {
            return uri;
        }
        let rooted = above.get(SCHEME..).unwrap_or_default();
        let Some(slash) = rooted.rfind('/') else {
            return String::new();
        };
        above = above.get(..SCHEME + slash).unwrap_or_default();
    }
}

/// [`find_root`] from the directory at `path`, which starts with a
/// drive letter or is empty. Such a path is not clean, and gopls cleans
/// it anew at each step up, so that `C:/a/../b` looks in `C:/b`, in
/// `C:/`, in `C:/a` and in `C:/` again. It stops at the drive.
///
/// gopls steps from slash to slash and skips a run of them. This cuts
/// at every slash, which only looks in a directory it was in again.
fn find_on_drive<S: Source>(source: &S, path: &str, name: &str) -> String {
    let mut dir = path;
    while !dir.is_empty() {
        let uri = uri_from_path(&gopath::join(dir, name));
        if source.exists(&uri) {
            return uri;
        }
        dir = dir.get(..dir.rfind('/').unwrap_or(0)).unwrap_or_default();
    }
    String::new()
}

/// The first port in gopls's order that the open file `uri` is built
/// for, if it is a Go or assembly file that a folder with the
/// environment `env` does not build.
fn port_of<S: Source>(
    workspace: &Workspace<'_, S>,
    env: &GoEnv,
    uri: &str,
) -> Option<(&'static str, &'static str)> {
    let kind = kind_of(workspace.source, uri).and_then(Kind::built)?;
    let content = workspace.source.read(uri).ok()?;
    let kept = constraint_file(kind, &content);
    let mut judge = workspace.build.judge(&path(uri), &kept);
    if judge.is_for(&env.goos, &env.goarch) {
        return None;
    }
    let mut ports = PORTS.iter().copied();
    ports.find(|&(goos, goarch)| judge.is_for(goos, goarch))
}

/// The modules of a view of the module of `gomod` alone, in `folder`:
/// with `includeReplaceInWorkspace`, also the modules it replaces with
/// a directory, if the file can be parsed.
fn module_alone<S: Source>(source: &S, folder: &Folder, gomod: &str) -> BTreeSet<String> {
    let wanted = folder.settings.flag(Flag::INCLUDE_REPLACE_IN_WORKSPACE);
    let replaced = wanted.then(|| modules::of_mod(source, gomod)).flatten();
    replaced.unwrap_or_else(|| BTreeSet::from([gomod.to_owned()]))
}

/// The directory of the file `uri` names, as a URI.
fn dir_of(uri: &str) -> String {
    uri_from_path(&protocol::dir_path(uri).unwrap_or_default())
}

/// The view of `folder`, which is at `index` among the folders, or the
/// one that holds the open file `file` of that folder and builds it:
/// gopls's `defineView`.
///
/// A driver decides first, then a `go.work` file unless `GO111MODULE`
/// or `GOWORK` is `off`, then the nearest `go.mod` file unless
/// `GO111MODULE` is `off`, then a place under `GOPATH` unless
/// `GO111MODULE` is `on`. What is left is a directory on its own. A
/// file in a module that the `go.work` file leaves out gets a view of
/// that module with `GOWORK` off.
pub(super) fn define<S: Source>(
    workspace: &Workspace<'_, S>,
    index: usize,
    folder: &Folder,
    file: Option<&str>,
) -> Definition {
    let (source, env) = (workspace.source, &folder.env);
    let dir = file.map_or_else(
        || path(&folder.dir).into_owned(),
        |file| protocol::dir_path(file).unwrap_or_default(),
    );
    let here = uri_from_path(&dir);
    let from_env = !matches!(env.gowork.as_str(), "" | "off");
    let gowork = if from_env {
        uri_from_path(&env.gowork)
    } else {
        find_root(source, &here, "go.work")
    };
    let gomod = find_root(source, &here, "go.mod");
    let mut view = Definition {
        folder: index,
        kind: ViewType::AdHoc,
        root: here,
        gomod,
        gowork,
        modules: Ok(BTreeSet::new()),
        port: file.and_then(|file| port_of(workspace, env, file)),
        gowork_off: false,
    };
    let mode = env.go111module.as_str();
    // No `GOPATH` is one empty root here and no root in Go, and a rooted
    // directory is under neither.
    let mut roots = env.gopath.split(':');
    let mut under_gopath = || roots.any(|root| in_dir(&gopath::join(root, "src"), &dir));
    if !env.driver.is_empty() {
        view.kind = ViewType::GoPackagesDriver;
    } else if mode != "off" && env.gowork != "off" && !view.gowork.is_empty() {
        view.kind = ViewType::GoWork;
        if !from_env {
            view.root = dir_of(&view.gowork);
        }
        view.modules = modules::of_work(source, &view.gowork);
        let left_out = |modules: &BTreeSet<String>| !modules.contains(&view.gomod);
        let alone = file.is_some() && !view.gomod.is_empty();
        if alone && view.modules.as_ref().is_ok_and(left_out) {
            view.kind = ViewType::GoMod;
            view.root = dir_of(&view.gomod);
            view.modules = Ok(module_alone(source, folder, &view.gomod));
            view.gowork_off = true;
        }
    } else if mode != "off" && !view.gomod.is_empty() {
        view.kind = ViewType::GoMod;
        view.root = dir_of(&view.gomod);
        view.modules = Ok(module_alone(source, folder, &view.gomod));
    } else if mode != "on" && under_gopath() {
        view.kind = ViewType::Gopath;
    }
    view
}
