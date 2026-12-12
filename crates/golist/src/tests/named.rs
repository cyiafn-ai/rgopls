//! Go files on the command line, where the records cannot show it: a
//! NUL byte at the top of a file, a link that is named as a Go file,
//! and an entry of GOPATH that the `go` command refuses.

use super::edges::{build, memory};
use super::{Memory, limited};
use crate::{Kind, ModuleMode, NeedsGo, Proxy, Request, Toolchain, WorkFile, list};

/// A module with one Go file.
const MODULE: &[u8] = b"-- go.mod --\nmodule example.com/m\n\ngo 1.27\n-- a.go --\npackage a\n";

/// How many packages outside GOROOT are listed for `arguments` from
/// the directory `/r/m`, with GO111MODULE set to `modules` and GOPATH
/// to `gopath`.
fn listed(
    files: &Memory,
    modules: ModuleMode,
    gopath: &[&str],
    arguments: &[&str],
) -> Result<usize, NeedsGo> {
    let request = Request {
        toolchain: Toolchain {
            goroot: "/r/goroot",
            version: "1.27.0",
            switches: false,
        },
        context: &build("linux", "amd64", false),
        modules,
        work: WorkFile::Auto,
        gopath,
        module_cache: "/r/mc",
        proxy: Proxy::Servers,
        dir: "/r/m",
        patterns: arguments,
        tests: false,
    };
    let listing = list(files, &request)?;
    let ours = |package: &&crate::Package| !package.dir.starts_with("/r/goroot");
    Ok(listing.packages.iter().filter(ours).count())
}

#[test]
fn a_nul_byte_stops_the_go_command_where_it_reads_the_imports_first() {
    limited(|| {
        let mut files = memory("/r", MODULE);
        files.add("/r/m", b"-- nul.go --\n\0package a\n", true);
        // With modules the loader of modules reads the imports of the
        // files, and stops at the byte.
        let with_modules = listed(&files, ModuleMode::On, &[], &["nul.go"]);
        assert_eq!(with_modules, Err(NeedsGo::FilesStop));
        // Without modules only the parser reads the file, and its
        // error is the error of the package.
        let without = listed(&files, ModuleMode::Off, &[], &["nul.go"]);
        assert_eq!(without, Ok(1));
        assert_eq!(listed(&files, ModuleMode::On, &[], &["a.go"]), Ok(1));
    });
}

#[test]
fn a_link_named_as_a_go_file_is_left_to_the_go_command() {
    limited(|| {
        let mut files = memory("/r", MODULE);
        files.enter("/r/m/link.go", Kind::Other);
        let refused = listed(&files, ModuleMode::On, &[], &["a.go", "link.go"]);
        assert_eq!(refused, Err(NeedsGo::Irregular("/r/m/link.go".into())));
    });
}

#[test]
fn go_files_ask_for_gopath_with_modules_too() {
    limited(|| {
        let files = memory("/r", MODULE);
        // The files of a directory of GOPATH are a package of GOPATH
        // while they are loaded, so the entries count.
        let refused = listed(&files, ModuleMode::On, &["rel"], &["a.go"]);
        assert_eq!(refused, Err(NeedsGo::GopathEntry("rel".into())));
        let inside = listed(&files, ModuleMode::On, &["/r"], &["a.go"]);
        assert_eq!(inside, Ok(1), "GOPATH/src has the files, not GOPATH");
        // The `go` command stops over the entry whatever it lists.
        let refused = listed(&files, ModuleMode::On, &["rel"], &["."]);
        assert_eq!(refused, Err(NeedsGo::GopathEntry("rel".into())));
    });
}
