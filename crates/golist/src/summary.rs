//! What the `go.mod` file of a module that is not a main one says:
//! Go's `rawGoModSummary`, for a file of the module cache and for the
//! file of a directory that a `replace` line puts in a module's place.

use std::cmp::Ordering;

use gomodfile::File;
use gopath::join;
use gover::compare;

use super::files::Files;
use super::gomod::{FIRST_PRUNED_GO, FIRST_STRICT_GO};
use super::modcache::{Release, file, has_place, proxied};
use super::modules::{Trouble, go_mod_key, lacks_sum};
use super::needs::{NeedsGo, Step};
use super::request::Proxy;
use super::session::Session;
use super::sums::go_mod_hash;

/// What a `go.mod` file starts with that an early `go` command wrote
/// for a module without one. The `go` command fetches such a file anew.
const OLD_PREFIX: &[u8] = b"//vgo 0.0.";

/// What a `go.mod` file of the module cache says: Go's
/// `modFileSummary`.
#[derive(Debug)]
pub struct Summary {
    /// The version of the `go` line, as written, or `None` without one.
    pub go_version: Option<Box<str>>,
    /// What the module requires, in the order of the file. A module for
    /// Go 1.21 or later requires that Go as the module `go`.
    pub requires: Vec<Release>,
}

impl Summary {
    /// Whether the modules this one requires are all it builds with, so
    /// that their `go.mod` files need not be read: Go's `pruned`.
    pub(crate) fn is_pruned(&self) -> bool {
        self.go_version
            .as_deref()
            .is_some_and(|version| compare(version, FIRST_PRUNED_GO) != Ordering::Less)
    }
}

/// What it means that the module cache lacks the `go.mod` file of
/// `release`, or has one that the `go` command fetches anew: the `go`
/// command downloads the file, or cannot. It cannot where GOPROXY is
/// `off`, or is a directory without such a file. That is asked for a
/// workspace alone, which is where the `go` command goes on without
/// the file.
fn absent<F: Files>(session: &mut Session<'_, F>, release: &Release) -> Step<Trouble> {
    let is_lost = match session.request.proxy {
        _ if !session.mains.is_workspace() => false,
        Proxy::Servers => false,
        Proxy::Off => true,
        Proxy::Dir(dir) => !session.tree.is_file(&join(dir, &proxied(release, "mod")))?,
    };
    Ok(if is_lost {
        Trouble::Unreachable
    } else {
        Trouble::Download
    })
}

/// Reads the `go.mod` file of `release` from the module cache: Go's
/// `rawGoModSummary` with the checks of `goModSummary` after it. The
/// file must declare one of the module paths `declared`: the path of
/// `release`, and for a version that a `replace` line puts in the
/// place of a module, also the path of that module.
pub fn in_cache<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
    declared: &[&str],
) -> Step<Result<Summary, Trouble>> {
    let cache = session.request.module_cache;
    let name = file(cache, release, "mod");
    if !has_place(release) {
        return Err(NeedsGo::ModuleCache(name.into()));
    }
    if !session.tree.is_file(&name)? {
        return Ok(Err(absent(session, release)?));
    }
    let data = session.tree.read(&name)?;
    if data.starts_with(OLD_PREFIX) {
        return Ok(Err(absent(session, release)?));
    }
    let version = go_mod_key(&release.version);
    if lacks_sum(session, &release.path, &version)? {
        return Ok(Err(Trouble::Sum));
    }
    let sums = session.modules.sums();
    sums.check(&release.path, &version, &go_mod_hash(&data))?;
    let unread =
        || NeedsGo::DependencyGoMod(format!("{}@{}", release.path, release.version).into());
    let local = session.request.toolchain.version;
    summarise(&data, declared, local).ok_or_else(unread)
}

/// What the `go.mod` file with the bytes `data` says to a toolchain
/// of the version `local`: Go's `summaryFromModFile` of what its
/// `ParseLax` reads, which passes over what only a main module may
/// say. Where that reading fails there is `None`, and the file is left
/// to the `go` command, which has words for it. So it is where the
/// file declares none of the modules `declared`, where there are any:
/// a file of the module cache must declare one.
pub fn summarise(data: &[u8], declared: &[&str], local: &str) -> Option<Result<Summary, Trouble>> {
    let parsed = File::parse_lax("go.mod", data).ok()?;
    let text = |text| str::from_utf8(parsed.syntax.text(text)).ok();
    let module = parsed.module.and_then(|module| text(module.value));
    if !declared.is_empty() && !module.is_some_and(|module| declared.contains(&module)) {
        return None;
    }
    let go_version = match parsed.go {
        Some(go) => Some(text(go.value)?),
        None => None,
    };
    let mut requires = Vec::with_capacity(parsed.requires.len().saturating_add(1));
    for require in &parsed.requires {
        let (path, version) = (text(require.module.path)?, text(require.module.version)?);
        requires.push(Release::new(path, version));
    }
    let strict = go_version.filter(|go| compare(go, FIRST_STRICT_GO) != Ordering::Less);
    if let Some(go) = strict {
        requires.push(Release::new("go", go));
        if compare(go, local) == Ordering::Greater {
            return Some(Err(Trouble::TooNew));
        }
    }
    Some(Ok(Summary {
        go_version: go_version.map(Box::from),
        requires,
    }))
}

/// Reads the `go.mod` file of the directory `dir`, which a `replace`
/// line puts in the place of a module: Go's `rawGoModSummary` for a
/// directory. The file has no hash, and it may declare any module. It
/// was there and read here when the line was read.
pub fn in_directory<F: Files>(
    session: &Session<'_, F>,
    dir: &str,
) -> Step<Result<Summary, Trouble>> {
    let data = session.tree.read(&join(dir, "go.mod"))?;
    let read = summarise(&data, &[], session.request.toolchain.version);
    read.ok_or(NeedsGo::Internal)
}

/// What a module that stands for a version of Go requires: nothing, or
/// for the module `go` the toolchain of that version.
pub fn toolchain_summary(release: &Release) -> Summary {
    let is_strict =
        &*release.path == "go" && compare(&release.version, FIRST_STRICT_GO) != Ordering::Less;
    let toolchain = Release::new("toolchain", &format!("go{}", release.version));
    Summary {
        go_version: None,
        requires: if is_strict {
            vec![toolchain]
        } else {
            Vec::new()
        },
    }
}
