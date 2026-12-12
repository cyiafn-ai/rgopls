//! A listing without modules, where the records cannot show it: what
//! GOPATH is set to, the directory for temporary files, and a link in a
//! directory of GOPATH.

use super::edges::{build, memory};
use super::limited;
use crate::{Files, Kind, Listing, ModuleMode, NeedsGo, Proxy, Request, Toolchain, WorkFile, list};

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
        // With modules the `go` command stops over the entry too, and
        // says of a `go.mod` file in the first one that it passes it
        // over, which it does not.
        let mut files = files;
        files.add("/r/m", b"-- go.mod --\nmodule example.com/m\n", true);
        let refused = listed(&files, "/r", ModuleMode::Auto, &["p"], ".").unwrap_err();
        assert_eq!(refused, NeedsGo::GopathEntry("p".into()));
        files.add("/q", b"-- go.mod --\nmodule q\n", true);
        let listing = listed(&files, "/r", ModuleMode::Auto, &["/q", "/p"], ".").unwrap();
        let warning = "go: warning: ignoring go.mod in $GOPATH /q\n";
        assert_eq!((&*listing.warnings, listing.modules.len()), (warning, 1));
        let listing = listed(&files, "/r", ModuleMode::Auto, &["/p", "/q"], ".").unwrap();
        assert_eq!((&*listing.warnings, listing.modules.len()), ("", 1));
    });
}

#[test]
fn entries_of_gopath_inside_each_other_are_left_to_the_go_command() {
    limited(|| {
        // A directory has two import paths there, one for each entry.
        let files = memory("/r", b"-- a.go --\npackage a\n");
        for (first, second) in [
            ("/p", "/p/src/q"),
            ("/p/src/q", "/p"),
            ("/p", "/p/"),
            ("/q", "/r/goroot/src"),
        ] {
            let gopath = [first, second];
            let refused = listed(&files, "/r", ModuleMode::Off, &gopath, ".").unwrap_err();
            assert_eq!(refused, NeedsGo::GopathEntry(second.into()), "{second}");
        }
        let apart = ["/p", "/p2", "/r/goroot/pkg"];
        let listing = listed(&files, "/r", ModuleMode::Off, &apart, ".");
        assert!(listing.is_ok(), "{apart:?}");
    });
}

#[test]
fn a_link_that_a_pattern_of_packages_may_match_is_left_to_the_go_command() {
    limited(|| {
        // The `go` command warns about such a link where it leads to a
        // directory, which is not known here.
        let mut files = memory("/r", b"-- a.go --\npackage a\n");
        files.add("/p", b"-- src/x/x.go --\npackage x\n", true);
        files.enter("/p/src/link", Kind::Other);
        let gopath = ["/p"];
        for pattern in ["...", "l..."] {
            let refused = listed(&files, "/r", ModuleMode::Off, &gopath, pattern).unwrap_err();
            assert_eq!(
                refused,
                NeedsGo::Irregular("/p/src/link".into()),
                "{pattern}"
            );
        }
        // Where no name below the link can match, and for a pattern
        // without dots, the `go` command says nothing.
        for pattern in ["x/...", "x", "std", "all"] {
            let listing = listed(&files, "/r", ModuleMode::Off, &gopath, pattern);
            assert!(listing.is_ok(), "{pattern}");
        }
    });
}

#[test]
fn a_goroot_without_commands_is_left_to_the_go_command() {
    limited(|| {
        let mut files = memory("/r", b"-- a.go --\npackage a\n");
        files.add("/bare/goroot", b"-- src/fmt/fmt.go --\npackage fmt\n", true);
        let refused = listed(&files, "/bare", ModuleMode::Off, &[], "cmd").unwrap_err();
        assert_eq!(refused, NeedsGo::Pattern("cmd".into()));
        for (root, pattern) in [("/bare", "std"), ("/r", "cmd")] {
            let listing = listed(&files, root, ModuleMode::Off, &[], pattern);
            assert!(listing.is_ok(), "{pattern}");
        }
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
