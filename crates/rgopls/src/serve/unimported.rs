//! What a completion offers packages the file does not import from:
//! the packages of the view, with goimports' relevance, and whether
//! goimports' scan of the directories of modules is answered here;
//! what goimports reads of the Go environment first; and the members
//! of the packages of one name, which a selector offers.

use std::borrow::Cow;
use std::path::Path;

use super::server::Server;
use super::view::View;
use crate::gocommand::{Invocation, Surroundings, env_args, values};
use crate::golang::completion::{Known, Members, Offered, Unimported, exported};
use crate::golang::stdlib;
use crate::metadata::Package;

/// The variables goimports needs of the Go environment: its
/// `requiredGoEnvVars`.
const REQUIRED: [&str; 12] = [
    "GO111MODULE",
    "GOFLAGS",
    "GOINSECURE",
    "GOMOD",
    "GOMODCACHE",
    "GONOPROXY",
    "GONOSUMDB",
    "GOPATH",
    "GOPROXY",
    "GOROOT",
    "GOSUMDB",
    "GOWORK",
];

/// What goimports read of the Go environment of a view, as far as
/// rgopls uses it: gopls's `ProcessEnv` once it is initialized.
#[derive(Clone, Debug, Default)]
pub struct ImportsEnv {
    /// `GOMOD`.
    gomod: String,
    /// `GOWORK`.
    gowork: String,
    /// `GOMODCACHE`.
    gomodcache: String,
    /// `GOPATH`.
    gopath: String,
    /// `GOROOT`.
    goroot: String,
}

impl ImportsEnv {
    /// Whether goimports resolves imports with modules, and not
    /// with `GOPATH`: its `GetResolver`.
    fn modules(&self) -> bool {
        !self.gomod.is_empty() || !matches!(&*self.gowork, "" | "off")
    }
}

/// Reads what goimports needs of the Go environment of `view`, with
/// the `go` command `host` finds: gopls's `ProcessEnv.init`. It asks
/// `go env` in the root of the view, with the setting `env` and the
/// folder's `GO111MODULE`, unless those and the server's variables
/// already set every variable it needs.
///
/// # Errors
///
/// When the command fails or prints what is not JSON.
pub(super) fn read_env(
    host: &Surroundings,
    view: &View,
    cancelled: &dyn Fn() -> bool,
) -> Result<ImportsEnv, String> {
    let env = super::loading::env_of_folder(view);
    let env: Vec<(&str, &str)> = env
        .iter()
        .map(|(name, value)| (&**name, &**value))
        .collect();
    let root = protocol::path_of(&view.definition.root).unwrap_or_default();
    let args = env_args(&REQUIRED);
    let invocation = Invocation {
        verb: "env",
        args: &args,
        env: &env,
        dir: &root,
    };
    let set = |name: &str| env.iter().any(|(key, _)| *key == name) || host.variable(name).is_some();
    let [
        _,
        _,
        _,
        gomod,
        gomodcache,
        _,
        _,
        gopath,
        _,
        goroot,
        _,
        gowork,
    ] = if REQUIRED.iter().all(|name| set(name)) {
        REQUIRED.map(|name| host.seen(&invocation, name))
    } else {
        values(&host.go(&invocation, cancelled)?, REQUIRED)?
    };
    Ok(ImportsEnv {
        gomod,
        gowork,
        gomodcache,
        gopath,
        goroot,
    })
}

/// What `unimported` gives where goimports would scan `GOPATH`, a
/// vendor directory, dependencies or the module cache.
const BEYOND: &str = "rgopls: completion of packages outside the workspace and the standard library is not built yet";

/// The relevance goimports gives a package of the standard library.
const MAX_RELEVANCE: f64 = 7.0;

/// The packages of `view` a file at `uri` may be offered, gopls's
/// `AllMetadata` without test variants and commands, and whether
/// goimports would find more.
pub(super) fn unimported(view: &View, env: &ImportsEnv, uri: &str) -> Unimported {
    let mut beyond = None;
    let modules = env.modules();
    let known = view.packages.graph.packages().iter().filter_map(|package| {
        if !package.for_test.as_str().is_empty() || package.name == "main" {
            return None;
        }
        let path = package.pkg_path.as_str();
        let relevance = if stdlib::has_package(path) {
            Some(MAX_RELEVANCE)
        } else {
            match package.module.as_deref() {
                // Without modules goimports' resolver is GOPATH's.
                _ if !modules => Some(MAX_RELEVANCE - 1.0),
                None => Some(MAX_RELEVANCE - 4.0),
                Some(module) if module.version.is_empty() && module.replace.is_none() => {
                    Some(MAX_RELEVANCE - 1.0 + major(&module.path))
                }
                // goimports' relevance of a dependency turns on whether
                // it is indirect, which the build list says.
                Some(_) => {
                    beyond = Some(BEYOND);
                    None
                }
            }
        };
        Some(Known {
            path: path.to_owned(),
            name: package.name.clone(),
            relevance,
        })
    });
    let known: Vec<Known> = known.collect();
    let vendored = view.mod_files().any(|gomod| {
        protocol::dir_path(gomod).is_ok_and(|dir| Path::new(&dir).join("vendor").exists())
    });
    let scanned = if modules {
        vendored || holds(&env.gomodcache, "cache")
    } else {
        let mut entries = env.gopath.split(':').filter(|entry| !entry.is_empty());
        entries.any(|entry| holds(&format!("{entry}/src"), ""))
    };
    if scanned {
        beyond = Some(BEYOND);
    }
    Unimported {
        known,
        beyond,
        goroot: env.goroot.clone(),
        file: protocol::path_of(uri).map_or_else(|_| String::new(), Cow::into_owned),
    }
}

/// What goimports' `modRelevance` adds for the major version a module
/// path ends in, as `/v2` or `.v2`: a thousandth of it.
fn major(path: &str) -> f64 {
    gomodfile::path_major(path.as_bytes())
        .and_then(|version| version.find('v').map(|at| (version, at)))
        .and_then(|(version, at)| version.get(at + 1..))
        .and_then(|number| number.parse::<f64>().ok())
        .map_or(0.0, |number| number / 1000.0)
}

/// Whether the directory `dir` holds anything but `skipped`: the
/// `cache` directory of the module cache.
pub(super) fn holds(dir: &str, skipped: &str) -> bool {
    std::fs::read_dir(dir)
        .is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name() != skipped))
}

/// The members of the packages of `view` named `name` for a completion
/// in the file at `uri` of the package `current`: the packages it
/// imports, the others, and those its files import by that name
/// (gopls's `findPackageIDs` and `explicitPkgName`). gopls walks the
/// packages in the order of a Go map; here they come in the order of
/// their IDs.
pub(super) fn members_named<W: std::io::Write + Send>(
    server: &Server<W>,
    view: &View,
    (current, uri): (&Package, &str),
    name: &str,
) -> Members {
    let graph = &view.packages.graph;
    let (mut ours, mut others) = (Vec::new(), Vec::new());
    for package in graph
        .packages()
        .iter()
        .filter(|package| package.name == name)
    {
        let imported = current
            .deps_by_pkg_path
            .iter()
            .any(|(_, id)| *id == package.id);
        if imported { &mut ours } else { &mut others }.push(&**package);
    }
    let mut explicit = Vec::new();
    for file in &current.compiled_go_files {
        let Ok(file) = server.session.go_file(file.as_str()) else {
            continue;
        };
        for (path, _) in file
            .renamed()
            .into_iter()
            .filter(|(_, named)| named == name)
        {
            let packages: Vec<&Package> = graph.for_package_path(&path).map(|p| &**p).collect();
            explicit.push(offered(server, &packages));
        }
    }
    Members {
        name: name.to_owned(),
        file: protocol::path_of(uri).map_or_else(|_| String::new(), Cow::into_owned),
        ours: offered(server, &ours),
        others: offered(server, &others),
        explicit,
        cached: holds(&view.folder.env.gomodcache, "cache"),
    }
}

/// The exported members of the files of `packages`: gopls's
/// `Snapshot.Symbols`, which gives nothing for any where a file of one
/// cannot be read.
fn offered<W: std::io::Write + Send>(server: &Server<W>, packages: &[&Package]) -> Vec<Offered> {
    let mut all = Vec::with_capacity(packages.len());
    for package in packages {
        let mut uris: Vec<&str> = Vec::new();
        for uri in package.go_files.iter().chain(&package.compiled_go_files) {
            if !uris.contains(&uri.as_str()) {
                uris.push(uri.as_str());
            }
        }
        let Some(&first) = uris.first() else {
            continue;
        };
        let mut members = Vec::new();
        for uri in uris {
            let Ok(file) = server.session.go_file(uri) else {
                return Vec::new();
            };
            members.extend(exported(&file));
        }
        all.push(Offered {
            path: package.pkg_path.as_str().to_owned(),
            file: protocol::path_of(first).map_or_else(|_| String::new(), Cow::into_owned),
            members,
        });
    }
    all
}
