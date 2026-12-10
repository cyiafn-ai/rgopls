//! A listing without modules, where the records cannot show it: what
//! GOPATH is set to, the directory for temporary files, and a package
//! of GOROOT that imports what the made-up GOROOT does not have.

use super::edges::{build, memory};
use super::limited;
use crate::{Files, Listing, ModuleMode, NeedsGo, Proxy, Request, Toolchain, WorkFile, list};

/// Lists `pattern` from the directory `m` of `root` for the setting
/// `modules` of GO111MODULE, with GOPATH set to `gopath`.
fn listed<F: Files>(
    files: &F,
    root: &str,
    modules: ModuleMode,
    gopath: &[&str],
    pattern: &str,
) -> Result<Listing, NeedsGo> {
    let request = Request {
        toolchain: Toolchain {
            goroot: &format!("{root}/goroot"),
            version: "1.27.0",
            switches: false,
        },
        context: &build("linux", "amd64", false),
        modules,
        work: WorkFile::Auto,
        gopath,
        module_cache: &format!("{root}/mc"),
        proxy: Proxy::Servers,
        dir: &format!("{root}/m"),
        patterns: &[pattern],
        tests: false,
    };
    list(files, &request)
}

/// The error of the one package of `listing` that has one.
fn error_of(listing: &Listing) -> &str {
    let mut errors = listing.packages.iter().filter_map(|package| package.error);
    let error = errors.next().and_then(|id| listing.error(id)).unwrap();
    assert_eq!(errors.next(), None, "one package with an error");
    &error.err
}

#[test]
fn the_entries_of_gopath_are_named_where_a_package_is_nowhere() {
    limited(|| {
        // Texts of Go's `build.Import`.
        let files = memory("/r", b"-- a.go --\npackage a\n\nimport \"nosuch\"\n");
        let none = listed(&files, "/r", ModuleMode::Auto, &[], ".").unwrap();
        assert_eq!(none.modules, Vec::new());
        assert_eq!(
            error_of(&none),
            "cannot find package \"nosuch\" in any of:\n\
             \t/r/goroot/src/nosuch (from $GOROOT)\n\
             \t($GOPATH not set. For more details see: 'go help gopath')"
        );
        let two = listed(&files, "/r", ModuleMode::Off, &["/p", "", "/q/"], ".").unwrap();
        assert_eq!(
            error_of(&two),
            "cannot find package \"nosuch\" in any of:\n\
             \t/r/goroot/src/nosuch (from $GOROOT)\n\
             \t/p/src/nosuch (from $GOPATH)\n\
             \t/q/src/nosuch"
        );
    });
}

#[test]
fn an_entry_of_gopath_that_go_refuses_is_left_to_it() {
    limited(|| {
        let files = memory("/r", b"-- a.go --\npackage a\n");
        for entry in ["p", "~/go", "/r/goroot", "/r/goroot/"] {
            let refused = listed(&files, "/r", ModuleMode::Auto, &["/p", entry], ".").unwrap_err();
            assert_eq!(refused, NeedsGo::GopathEntry(entry.into()), "{entry}");
        }
        // With modules GOPATH is not looked at.
        let mut files = files;
        files.add("/r/m", b"-- go.mod --\nmodule example.com/m\n", true);
        let listing = listed(&files, "/r", ModuleMode::Auto, &["p"], ".").unwrap();
        assert_eq!(listing.packages.len(), 1);
        assert_eq!(listing.modules.len(), 1);
    });
}

#[test]
fn a_go_mod_file_in_the_temporary_directory_is_left_to_the_go_command() {
    limited(|| {
        // The `go` command passes over `/tmp/go.mod` with a warning, and
        // then works without modules or gives up.
        let mut files = memory("/tmp", b"-- a.go --\npackage a\n");
        files.add("/tmp", b"-- go.mod --\nmodule example.com/tmp\n", true);
        for modules in [ModuleMode::On, ModuleMode::Auto] {
            let refused = listed(&files, "/tmp", modules, &[], ".").unwrap_err();
            assert_eq!(refused, NeedsGo::NoModule);
        }
        // Off, the file is not looked for.
        let listing = listed(&files, "/tmp", ModuleMode::Off, &[], ".").unwrap();
        assert_eq!(&*listing.packages[0].import_path, "_/tmp/m");
    });
}

#[test]
fn a_versioned_import_of_a_package_of_goroot_is_left_to_the_go_command() {
    limited(|| {
        let mut files = memory("/r", b"-- a.go --\npackage a\n\nimport \"nosuch/v2/x\"\n");
        // A package outside GOROOT gets Go's error.
        let listing = listed(&files, "/r", ModuleMode::Auto, &[], ".").unwrap();
        assert!(error_of(&listing).starts_with("cannot find package \"nosuch/v2/x\""));
        // For one of GOROOT, which has a `go.mod` file, the `go` command
        // looks for a module that leaves the version out.
        let versioned =
            b"-- src/strange/strange.go --\npackage strange\n\nimport \"nosuch/v2/x\"\n";
        files.add("/r/goroot", versioned, true);
        let refused = listed(&files, "/r", ModuleMode::Auto, &[], "strange").unwrap_err();
        assert_eq!(refused, NeedsGo::Versioned("nosuch/v2/x".into()));
        // A path that names a directory of GOROOT stays as it is.
        files.add(
            "/r/goroot",
            b"-- src/nosuch/v2/x/x.go --\npackage x\n",
            true,
        );
        let listing = listed(&files, "/r", ModuleMode::Auto, &[], "strange").unwrap();
        let paths = listing.packages.iter().map(|package| &*package.import_path);
        assert_eq!(paths.collect::<Vec<_>>(), ["nosuch/v2/x", "strange"]);
    });
}
