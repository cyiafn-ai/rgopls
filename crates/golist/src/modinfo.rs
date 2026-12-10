//! What `go list` says of a module of the module cache that a listed
//! package is in: Go's `moduleInfo`.

use super::files::Files;
use super::modcache::{Release, dir, file, read_info};
use super::modules::{Trouble, go_mod_key, kept_go_version, summary};
use super::needs::{NeedsGo, Step};
use super::package::{Loading, Owner, PackageId};
use super::replace::Target;
use super::session::Session;
use super::vendor::Vendored;
use gopath::join;

/// A module that the build takes from the module cache, or from what
/// a `replace` line puts in its place: a directory or another version
/// of the module cache.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Required {
    /// Its path.
    pub path: Box<str>,
    /// Its version.
    pub version: Box<str>,
    /// What replaces it. Such a module has no time and no hashes, and
    /// its directory, `go.mod` file and Go version are those of the
    /// replacement. A directory has only its path as the line spells
    /// it, or in a workspace as seen from the `go.work` file, and its
    /// directory, `go.mod` file and Go version.
    pub replace: Option<Box<Self>>,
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
/// in.
fn describe<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
) -> Step<Result<Required, Trouble>> {
    let target = session.mains.replacements.of(release).cloned();
    if let Some(vendored) = session.mains.vendor.used() {
        return Ok(Ok(in_vendor(session, release, vendored, target)));
    }
    let read = summary(session, release)?.ok().ok_or(NeedsGo::Internal)?;
    // Go shows the version it kept for the module's own version.
    let kept = target
        .as_ref()
        .and_then(|_| kept_go_version(session, release));
    let go_version = kept.unwrap_or_else(|| read.go_version.clone().unwrap_or_default());
    let replace = match target {
        None => {
            return Ok(
                as_cached(session, release, go_version)?.map(|cached| Required {
                    is_indirect: session.modules.is_indirect(&release.path),
                    ..cached
                }),
            );
        }
        // Go asks no server and no `.info` file for a directory.
        Some(Target::Dir { shown, dir }) => Required {
            path: shown,
            go_mod: join(&dir, "go.mod").into(),
            dir,
            go_version,
            ..Required::default()
        },
        Some(Target::Module(actual)) => match as_cached(session, &actual, go_version)? {
            Ok(replace) => replace,
            Err(trouble) => return Ok(Err(trouble)),
        },
    };
    Ok(Ok(Required {
        path: release.path.clone(),
        version: release.version.clone(),
        is_indirect: session.modules.is_indirect(&release.path),
        dir: replace.dir.clone(),
        go_mod: replace.go_mod.clone(),
        go_version: replace.go_version.clone(),
        replace: Some(Box::new(replace)),
        ..Required::default()
    }))
}

/// What `go list` says of `release`, a module of the vendor directory
/// `vendored` that `target` may replace. The `go` command reads only
/// `vendor/modules.txt` for it: the Go version is that of its `## go`
/// line, and a replacement has the directory it names but the module
/// does not.
fn in_vendor<F: Files>(
    session: &Session<'_, F>,
    release: &Release,
    vendored: &Vendored,
    target: Option<Target>,
) -> Required {
    let go_version: Box<str> = vendored.go_version(release).unwrap_or_default().into();
    let replace = target.map(|target| {
        Box::new(match target {
            Target::Dir { shown, dir } => Required {
                path: shown,
                go_mod: join(&dir, "go.mod").into(),
                dir,
                go_version: go_version.clone(),
                ..Required::default()
            },
            Target::Module(actual) => Required {
                path: actual.path,
                version: actual.version,
                go_version: go_version.clone(),
                ..Required::default()
            },
        })
    });
    Required {
        path: release.path.clone(),
        version: release.version.clone(),
        is_indirect: session.modules.is_indirect(&release.path),
        go_version,
        replace,
        ..Required::default()
    }
}

/// What `go list` says of `release` as the module cache has it, whose
/// `go.mod` file has the Go version `go_version`. The module cache
/// says when the version was made in a file that the walk did not
/// need: where it is missing, the `go` command asks a server.
fn as_cached<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
    go_version: Box<str>,
) -> Step<Result<Required, Trouble>> {
    let cache = session.request.module_cache;
    let name = file(cache, release, "info");
    if !session.tree.is_file(&name)? {
        return Ok(Err(Trouble::Download));
    }
    let info = read_info(&session.tree.read(&name)?);
    let Some(info) = info.filter(|info| info.version == release.version) else {
        return Err(NeedsGo::ModuleCache(name.into()));
    };
    let sums = session.modules.sums();
    let shown = |version: &str| sums.recorded(&release.path, version).unwrap_or_default();
    Ok(Ok(Required {
        path: release.path.clone(),
        version: info.version,
        time: info.time,
        dir: dir(cache, release).into(),
        go_mod: file(cache, release, "mod").into(),
        go_version,
        sum: shown(&release.version).into(),
        go_mod_sum: shown(&go_mod_key(&release.version)).into(),
        ..Required::default()
    }))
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
