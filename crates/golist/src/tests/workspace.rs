//! A workspace, where the records cannot show it: a `go.work` file above
//! GOROOT, a module of the workspace inside GOROOT or the module cache,
//! and what a listing says of its main modules.

use super::edges::{build, memory};
use super::{Memory, limited};
use crate::{Listing, ModuleMode, NeedsGo, Owner, Proxy, Request, Toolchain, WorkFile, list};

/// A module that imports a package of the module `example.com/b`.
const MODULE: &[u8] = b"-- a.go --\npackage a\n\nimport _ \"example.com/b/lib\"\n";

/// The files of `MODULE` and of the module it imports from, under
/// `/r`, without a `go.work` file.
fn modules() -> Memory {
    let mut files = memory("/r", MODULE);
    let go_mod = |path: &str| format!("-- go.mod --\nmodule {path}\n\ngo 1.27\n");
    files.add("/r/m", go_mod("example.com/m").as_bytes(), true);
    files.add("/r/b", go_mod("example.com/b").as_bytes(), true);
    files.add("/r/b", b"-- lib/lib.go --\npackage lib\n", true);
    files
}

/// Lists `./...` from `dir` with GOWORK set to `work`.
fn listed(files: &Memory, dir: &str, work: WorkFile<'_>) -> Result<Listing, NeedsGo> {
    listed_by(files, "1.27.0", dir, work)
}

/// Lists `./...` from `dir` with GOWORK set to `work`, for the Go
/// installation of the version `version`.
pub fn listed_by(
    files: &Memory,
    version: &str,
    dir: &str,
    work: WorkFile<'_>,
) -> Result<Listing, NeedsGo> {
    let request = Request {
        toolchain: Toolchain {
            goroot: "/r/goroot",
            version,
            switches: false,
        },
        context: &build("linux", "amd64", false),
        modules: ModuleMode::On,
        work,
        gopath: &[],
        module_cache: "/r/mc",
        proxy: Proxy::Servers,
        dir,
        patterns: &["./..."],
        tests: false,
    };
    list(files, &request)
}

#[test]
fn a_listing_names_the_modules_of_the_workspace_in_its_order() {
    limited(|| {
        let mut files = modules();
        files.add("/r", b"-- go.work --\ngo 1.27\n\nuse ./b\nuse ./m\n", true);
        let listing = listed(&files, "/r/m", WorkFile::Auto).unwrap();
        let paths: Vec<&str> = listing.modules.iter().map(|module| &*module.path).collect();
        assert_eq!(paths, ["example.com/b", "example.com/m"]);
        let owners: Vec<(&str, Owner)> = listing
            .packages
            .iter()
            .map(|package| (&*package.import_path, package.module))
            .collect();
        assert_eq!(
            owners,
            [
                ("example.com/b/lib", Owner::Main(0)),
                ("example.com/m", Owner::Main(1)),
            ]
        );
    });
}

#[test]
fn gowork_decides_which_file_counts() {
    limited(|| {
        let mut files = modules();
        files.add("/r", b"-- go.work --\nuse ./nosuch\n", true);
        files.add(
            "/r/x",
            b"-- other.work --\ngo 1.27\n\nuse ../b\nuse ../m\n",
            true,
        );
        assert_eq!(
            listed(&files, "/r/m", WorkFile::Auto),
            Err(NeedsGo::WorkStops)
        );
        let off = listed(&files, "/r/m", WorkFile::Off).unwrap();
        assert_eq!(off.modules.len(), 1);
        let other = listed(&files, "/r/m", WorkFile::At("/r/x/other.work")).unwrap();
        assert_eq!(other.modules.len(), 2);
        let none = listed(&files, "/r/m", WorkFile::At("/r/x/none.work"));
        assert_eq!(none, Err(NeedsGo::WorkStops));
        let dir = listed(&files, "/r/m", WorkFile::At("/r/x"));
        assert_eq!(dir, Err(NeedsGo::WorkStops));
    });
}

#[test]
fn a_go_work_file_above_goroot_does_not_count() {
    limited(|| {
        // Go's `findWorkspaceFile` stops below GOROOT.
        let mut files = modules();
        files.add("/r", b"-- go.work --\nuse ./nosuch\n", true);
        files.add("/r/goroot/src/fmt", b"-- go.mod --\nmodule std\n", true);
        let in_goroot = listed(&files, "/r/goroot/src/fmt", WorkFile::Auto);
        assert_eq!(in_goroot, Err(NeedsGo::InGoroot));
        let named = listed(&files, "/r/goroot/src/fmt", WorkFile::At("/r/go.work"));
        assert_eq!(named, Err(NeedsGo::WorkStops));
    });
}

#[test]
fn a_module_of_the_workspace_inside_goroot_or_the_module_cache_is_left_to_go() {
    limited(|| {
        let mut files = modules();
        let go_mod = b"-- go.mod --\nmodule example.com/x\n\ngo 1.27\n";
        files.add("/r/goroot/x", go_mod, true);
        files.add("/r/mc/x", go_mod, true);
        files.add(
            "/r",
            b"-- go.work --\ngo 1.27\n\nuse ./m\nuse ./goroot/x\n",
            true,
        );
        assert_eq!(
            listed(&files, "/r/m", WorkFile::Auto),
            Err(NeedsGo::InGoroot)
        );
        files.add(
            "/r",
            b"-- go.work --\ngo 1.27\n\nuse ./m\nuse ./mc/x\n",
            true,
        );
        assert_eq!(
            listed(&files, "/r/m", WorkFile::Auto),
            Err(NeedsGo::InModuleCache)
        );
        // What stops the `go` command comes first.
        files.add("/r", b"-- go.work --\nuse ./mc/x\nuse ./nosuch\n", true);
        assert_eq!(
            listed(&files, "/r/m", WorkFile::Auto),
            Err(NeedsGo::WorkStops)
        );
    });
}

#[test]
fn a_module_for_a_newer_go_than_the_toolchain_stops_an_old_toolchain() {
    limited(|| {
        // Before Go 1.21 a module may be for a newer Go than `go.work`
        // is, and still not for a newer one than the toolchain.
        let mut files = memory("/r", b"-- a.go --\npackage a\n");
        files.add(
            "/r/m",
            b"-- go.mod --\nmodule example.com/m\n\ngo 1.20.5\n",
            true,
        );
        files.add("/r", b"-- go.work --\ngo 1.20\n\nuse ./m\n", true);
        let newer = listed_by(&files, "1.20.7", "/r/m", WorkFile::Auto).unwrap();
        assert_eq!(newer.modules.len(), 1);
        let older = listed_by(&files, "1.20.2", "/r/m", WorkFile::Auto);
        assert_eq!(older, Err(NeedsGo::WorkStops));
    });
}
