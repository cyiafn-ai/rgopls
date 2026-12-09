//! What `go list` says of a module of the module cache that a listed
//! package is in: Go's `moduleInfo`.

use super::files::Files;
use super::modcache::{Release, dir, file, read_info};
use super::modules::{Trouble, go_mod_key, summary};
use super::needs::{NeedsGo, Step};
use super::package::{Loading, Owner, PackageId};
use super::replace::Target;
use super::session::Session;
use gopath::join;

/// The directory that a `replace` line of a main module puts in the
/// place of a module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Replaced {
    /// The directory as `go list` names it: as the line spells it, or
    /// in a workspace as seen from the `go.work` file.
    pub path: Box<str>,
    /// The directory.
    pub dir: Box<str>,
    /// Its `go.mod` file.
    pub go_mod: Box<str>,
    /// The version of the `go` line of that file, or nothing without
    /// one.
    pub go_version: Box<str>,
}

/// A module that the build takes from the module cache, or from the
/// directory that a `replace` line puts in its place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Required {
    /// Its path.
    pub path: Box<str>,
    /// Its version.
    pub version: Box<str>,
    /// The directory that replaces it. Such a module has no time and
    /// no hashes, and its directory, `go.mod` file and Go version are
    /// those of the replacement.
    pub replace: Option<Replaced>,
    /// When the version was made, as the module cache has it.
    pub time: Box<str>,
    /// Whether no line of a main module's `go.mod` file requires it
    /// without the comment `// indirect`, and in a workspace no package
    /// of a main module imports from it.
    pub is_indirect: bool,
    /// The directory of its files.
    pub dir: Box<str>,
    /// Its `go.mod` file, which the module cache keeps apart from the
    /// directory.
    pub go_mod: Box<str>,
    /// The version of its `go` line, or nothing without one.
    pub go_version: Box<str>,
    /// The hash that `go.sum` has for its files, or nothing where
    /// `go.sum` has two.
    pub sum: Box<str>,
    /// The hash that `go.sum` has for its `go.mod` file.
    pub go_mod_sum: Box<str>,
}

/// What `go list` says of `release`, a module that a package was found
/// in. The module cache says when the version was made in a file that
/// the walk did not need: where it is missing, the `go` command asks a
/// server.
fn describe<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
) -> Step<Result<Required, Trouble>> {
    if let Some(target) = session.mains.replacements.of(release).cloned() {
        return replaced(session, release, target).map(Ok);
    }
    let cache = session.request.module_cache;
    let name = file(cache, release, "info");
    if !session.tree.is_file(&name)? {
        return Ok(Err(Trouble::Download));
    }
    let info = read_info(&session.tree.read(&name)?);
    let Some(info) = info.filter(|info| info.version == release.version) else {
        return Err(NeedsGo::ModuleCache(name.into()));
    };
    let read = summary(session, release)?.ok().ok_or(NeedsGo::Internal)?;
    let sums = session.modules.sums();
    let shown = |version: &str| sums.recorded(&release.path, version).unwrap_or_default();
    Ok(Ok(Required {
        path: release.path.clone(),
        version: info.version,
        replace: None,
        time: info.time,
        is_indirect: session.modules.is_indirect(&release.path),
        dir: dir(cache, release).into(),
        go_mod: file(cache, release, "mod").into(),
        go_version: read.go_version.clone().unwrap_or_default(),
        sum: shown(&release.version).into(),
        go_mod_sum: shown(&go_mod_key(&release.version)).into(),
    }))
}

/// What `go list` says of `release`, which the directory `target`
/// replaces: Go asks no server and no `.info` file for such a module.
fn replaced<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
    target: Target,
) -> Step<Required> {
    let read = summary(session, release)?.ok().ok_or(NeedsGo::Internal)?;
    let go_version = read.go_version.clone().unwrap_or_default();
    let go_mod: Box<str> = join(&target.dir, "go.mod").into();
    Ok(Required {
        path: release.path.clone(),
        version: release.version.clone(),
        is_indirect: session.modules.is_indirect(&release.path),
        dir: target.dir.clone(),
        go_mod: go_mod.clone(),
        go_version: go_version.clone(),
        replace: Some(Replaced {
            path: target.shown,
            dir: target.dir,
            go_mod,
            go_version,
        }),
        ..Required::default()
    })
}

/// The module that the walk used as number `used`, described. Trouble
/// with it is owed to the `go` command, as trouble of the walk is.
fn described<F: Files>(session: &mut Session<'_, F>, used: usize) -> Step<Required> {
    let release = session.modules.all_used().get(used).cloned();
    let release = release.ok_or(NeedsGo::Internal)?;
    Ok(describe(session, &release)?.unwrap_or_else(|trouble| {
        session.modules.owe(trouble);
        Required::default()
    }))
}

/// The modules of the module cache that the packages `order` of
/// `packages` are in, each described once. Every package is given the
/// place of its module among them.
///
/// A module that the walk found a package in is described although no
/// package of it is listed. The `go` command reads ahead: it loads the
/// imports of a package beside the listing, also where the package has
/// an error and the listing stops there, and describes the module of
/// each. Whether it gets that far is a race inside it, so a module it
/// may ask a server about is one it is left to.
pub fn describe_all<F: Files>(
    session: &mut Session<'_, F>,
    packages: &mut [Loading],
    order: &[PackageId],
) -> Step<Vec<Required>> {
    let mut places: Vec<usize> = Vec::new();
    let mut required = Vec::new();
    for id in order {
        let Some(package) = packages.get_mut(id.0) else {
            continue;
        };
        let Owner::Required(used) = package.public.module else {
            continue;
        };
        let known = places.iter().position(|place| *place == used);
        let place = known.unwrap_or(places.len());
        package.public.module = Owner::Required(place);
        if known.is_none() {
            places.push(used);
            required.push(described(session, used)?);
        }
    }
    let walked = 0..session.modules.all_used().len();
    for unlisted in walked.filter(|used| !places.contains(used)) {
        described(session, unlisted)?;
    }
    session.modules.settle()?;
    Ok(required)
}
