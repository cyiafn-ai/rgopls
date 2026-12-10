//! What the records cannot show: the disk of the machine, a file that
//! cannot be read, an entry that is no file, and nesting that would
//! need a deep stack.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::thread;
use std::time::{Duration, SystemTime};

use gobuild::Context;
use recorded::scratch;

use super::{GOROOT, Memory, limited};
use crate::{
    Disk, Files, Folder, Kind, Listing, ModuleMode, NeedsGo, Owner, Proxy, Request, Toolchain,
    WorkFile, list,
};

/// A module with a command, and a package that imports what is not
/// there.
const MODULE: &[u8] = b"-- go.mod --
module example.com/m

go 1.27
-- main.go --
package main

import (
	\"fmt\"

	\"example.com/m/lib\"
)

func main() { fmt.Println(lib.Name) }
-- lib/lib.go --
package lib

import \"nosuch\"

const Name = \"lib\"
";

/// The stack of a thread that shows that nothing nests calls as deep as
/// its input nests.
const SMALL_STACK: usize = 128 * 1024;

/// The build for a system, with cgo or without.
pub fn build(goos: &str, goarch: &str, cgo_enabled: bool) -> Context {
    Context {
        goos: goos.into(),
        goarch: goarch.into(),
        compiler: "gc".into(),
        cgo_enabled,
        release: 27,
        build_tags: Vec::new(),
        tool_tags: Vec::new(),
    }
}

/// Lists `pattern` for the build `context` from the directory `m` of
/// `root`, with the Go installation in its directory `goroot`, and
/// with the packages that test the named ones when `tests` is set.
fn listed_for<F: Files>(
    files: &F,
    context: &Context,
    root: &str,
    pattern: &str,
    tests: bool,
) -> Result<Listing, NeedsGo> {
    let request = Request {
        toolchain: Toolchain {
            goroot: &format!("{root}/goroot"),
            version: "1.27.0",
            switches: false,
        },
        context,
        modules: ModuleMode::On,
        work: WorkFile::Auto,
        gopath: &[],
        module_cache: &format!("{root}/mc"),
        proxy: Proxy::Servers,
        dir: &format!("{root}/m"),
        patterns: &[pattern],
        tests,
    };
    list(files, &request)
}

/// Lists `pattern` as `listed_for` does, for linux on amd64 without cgo.
fn listed<F: Files>(files: &F, root: &str, pattern: &str) -> Result<Listing, NeedsGo> {
    listed_for(files, &build("linux", "amd64", false), root, pattern, false)
}

/// The made-up GOROOT and the module `module` in memory, under `root`.
pub fn memory(root: &str, module: &[u8]) -> Memory {
    let mut memory = Memory::default();
    memory.add(&format!("{root}/goroot"), GOROOT, true);
    memory.add(&format!("{root}/m"), module, true);
    memory
}

/// A file system where one path cannot be read.
struct Locked<'m> {
    /// What is there.
    inner: &'m Memory,
    /// The file or directory that refuses.
    path: &'m str,
}

impl Files for Locked<'_> {
    fn read_dir(&self, dir: &str) -> io::Result<Folder> {
        if dir == self.path {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.inner.read_dir(dir)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        if path == self.path {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.inner.read(path)
    }
}

#[test]
fn the_disk_is_read_as_the_memory_is() {
    limited(|| {
        let scratch = scratch("golist").unwrap();
        let root = scratch.to_str().unwrap();
        for (dir, archive) in [("goroot", GOROOT), ("m", MODULE)] {
            for file in txtar::parse(archive).files {
                let path = format!("{root}/{dir}/{}", file.name);
                fs::create_dir_all(path.rsplit_once('/').unwrap().0).unwrap();
                fs::write(path, &file.data).unwrap();
            }
        }
        let from_disk = listed(&Disk::new(), root, "./...").unwrap();
        let from_memory = listed(&memory(root, MODULE), root, "./...").unwrap();
        assert_eq!(from_disk.json(), from_memory.json());
        fs::remove_dir_all(&scratch).unwrap();

        let names: Vec<&str> = from_disk
            .packages
            .iter()
            .map(|package| &*package.import_path)
            .collect();
        assert!(names.contains(&"fmt"), "the standard library: {names:?}");
        assert_eq!(names.last(), Some(&"example.com/m"), "the command is last");
        let find = |path: &str| {
            let mut packages = from_disk.packages.iter();
            packages.find(|package| *package.import_path == *path)
        };
        let (lib, missing) = (find("example.com/m/lib").unwrap(), find("nosuch").unwrap());
        let error = from_disk.error(missing.error.unwrap()).unwrap();
        assert_eq!(
            &*error.err,
            format!("package nosuch is not in std ({root}/goroot/src/nosuch)")
        );
        let stack = ["example.com/m".into(), "example.com/m/lib".into()];
        assert_eq!(error.import_stack, stack, "the packages that lead to it");
        assert_eq!(
            lib.deps_errors,
            [missing.error.unwrap()],
            "the error of what it imports"
        );
        assert!(
            !lib.dep_only && lib.module == Owner::Main(0),
            "matched by the pattern"
        );
        assert!(
            missing.dep_only && missing.module == Owner::None,
            "only imported"
        );
    });
}

#[cfg(unix)]
#[test]
fn the_disk_tells_files_directories_and_the_rest_apart() {
    limited(|| {
        let scratch = scratch("golist").unwrap();
        let root = scratch.to_str().unwrap();
        fs::write(scratch.join("b.txt"), "b").unwrap();
        fs::create_dir_all(scratch.join("a")).unwrap();
        std::os::unix::fs::symlink("b.txt", scratch.join("c")).unwrap();
        std::os::unix::fs::symlink("a", scratch.join("d")).unwrap();
        let disk = Disk::new();
        let folder = disk.read_dir(root).unwrap();
        let seen: Vec<(&str, Kind)> = folder
            .entries
            .iter()
            .map(|entry| (&*entry.name, entry.kind))
            .collect();
        let wanted = [
            ("a", Kind::Dir),
            ("b.txt", Kind::File),
            ("c", Kind::Other),
            ("d", Kind::Other),
        ];
        assert_eq!(
            seen, wanted,
            "in the order of the names, links not followed"
        );
        assert_eq!(disk.read(&format!("{root}/b.txt")).unwrap(), b"b");
        let missing = disk.read_dir(&format!("{root}/nosuch")).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
        let no_dir = disk.read_dir(&format!("{root}/b.txt")).unwrap_err();
        assert_eq!(no_dir.kind(), ErrorKind::NotADirectory);
        fs::remove_dir_all(scratch).unwrap();
    });
}

#[test]
fn a_directory_is_fresh_for_two_seconds_after_a_file_changed() {
    limited(|| {
        let scratch = scratch("golist").unwrap();
        let root = scratch.to_str().unwrap();
        fs::create_dir_all(scratch.join("sub")).unwrap();
        assert!(!Disk::new().read_dir(root).unwrap().fresh, "no file at all");
        let file = scratch.join("a.go");
        fs::write(&file, "package a\n").unwrap();
        let now = SystemTime::now();
        let disk = Disk::at(now);
        let changed = |ago: Duration| {
            let handle = File::options().write(true).open(&file).unwrap();
            handle.set_modified(now.checked_sub(ago).unwrap()).unwrap();
            disk.read_dir(root).unwrap().fresh
        };
        assert!(!changed(Duration::from_secs(10)), "ten seconds ago");
        assert!(!changed(Duration::from_secs(2)), "two seconds ago");
        assert!(changed(Duration::from_millis(1999)), "less than two");
        assert!(changed(Duration::ZERO), "now");
        let later = now.checked_add(Duration::from_secs(60)).unwrap();
        let handle = File::options().write(true).open(&file).unwrap();
        handle.set_modified(later).unwrap();
        assert!(disk.read_dir(root).unwrap().fresh, "a time to come");
        fs::remove_dir_all(scratch).unwrap();
    });
}

#[test]
fn what_cannot_be_read_is_left_to_the_go_command() {
    limited(|| {
        let files = memory("", MODULE);
        for path in ["/m/lib/lib.go", "/m/lib", "/goroot/src/fmt", "/m/go.mod"] {
            let locked = Locked {
                inner: &files,
                path,
            };
            let Err(refused) = listed(&locked, "", "./...") else {
                panic!("{path} was not needed");
            };
            assert_eq!(
                refused,
                NeedsGo::Unreadable(format!("{path}: permission denied").into())
            );
            assert_eq!(
                refused.to_string(),
                format!("cannot read {path}: permission denied")
            );
        }
    });
}

#[test]
fn an_entry_that_is_no_file_is_left_to_the_go_command() {
    limited(|| {
        let mut files = memory("", MODULE);
        files.enter("/m/lib/link.go", Kind::Other);
        files.enter("/m/lib/other.go", Kind::Other);
        let refused = listed(&files, "", "./...").map(|listing| listing.packages.len());
        assert_eq!(
            refused,
            Err(NeedsGo::Irregular("/m/lib/link.go".into())),
            "the first of them is named"
        );
        // Outside the directories of the packages it is not looked at.
        let mut files = memory("", MODULE);
        files.enter("/m/testdata/link.go", Kind::Other);
        assert!(listed(&files, "", "./...").is_ok(), "a link elsewhere");
    });
}

#[test]
fn imports_nested_deep_need_no_deep_stack() {
    limited(|| {
        const DEPTH: usize = 3000;
        let mut module = String::from("-- go.mod --\nmodule example.com/m\n\ngo 1.27\n");
        for index in 0..DEPTH {
            write!(module, "-- p{index}/p.go --\npackage p\n").unwrap();
            if index + 1 < DEPTH {
                let next = index + 1;
                writeln!(module, "\nimport _ \"example.com/m/p{next}\"").unwrap();
            }
        }
        let files = memory("", module.as_bytes());
        let run = move || listed(&files, "", "./p0").map(|listing| listing.packages.len());
        let thread = thread::Builder::new().stack_size(SMALL_STACK).spawn(run);
        assert_eq!(thread.unwrap().join().unwrap(), Ok(DEPTH));
    });
}

#[test]
fn an_embed_pattern_of_many_elements_needs_no_deep_stack() {
    limited(|| {
        let pattern = vec!["*"; 4000].join("/");
        let module = format!(
            "-- go.mod --\nmodule example.com/m\n\ngo 1.27\n-- a.go --\npackage a\n\nimport \
             \"embed\"\n\n//go:embed {pattern}\nvar files embed.FS\n-- d/e/f.txt --\n"
        );
        let files = memory("", module.as_bytes());
        let run = move || listed(&files, "", ".");
        let thread = thread::Builder::new().stack_size(SMALL_STACK).spawn(run);
        let listing = thread.unwrap().join().unwrap().unwrap();
        let package = listing.packages.last().unwrap();
        let error = listing.error(package.error.unwrap()).unwrap();
        assert_eq!(
            &*error.err,
            format!("pattern {pattern}: no matching files found")
        );
    });
}

#[test]
#[cfg(unix)]
fn a_name_that_is_no_text_is_left_to_the_go_command() {
    limited(|| {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt as _;

        let scratch = scratch("golist-name").unwrap();
        File::create(scratch.join(OsStr::from_bytes(b"a\xff.go"))).unwrap();
        let refused = Disk::new().read_dir(scratch.to_str().unwrap()).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::InvalidData);
        assert_eq!(refused.to_string(), "a name that is no UTF-8");
    });
}

#[test]
fn a_go_mod_file_is_named_by_the_shorter_of_its_paths() {
    limited(|| {
        // From `/r/m` the file is `../go.mod`, which is as long as
        // `/r/go.mod`. Go takes the path from the working directory only
        // where it is shorter.
        let mut files = memory("/r", b"-- x.go --\npackage x\n");
        files.add("/r", b"-- go.mod --\nmodule example.com/r\n\nbogus\n", true);
        let refused = listed(&files, "/r", ".").unwrap_err();
        let text = refused.to_string();
        assert!(
            text.starts_with("go.mod does not parse: /r/go.mod:3"),
            "{text}"
        );
        files.add("/r/m/deep", b"-- y.go --\npackage y\n", true);
        let context = build("linux", "amd64", false);
        let request = Request {
            toolchain: Toolchain {
                goroot: "/r/goroot",
                version: "1.27.0",
                switches: false,
            },
            context: &context,
            modules: ModuleMode::On,
            work: WorkFile::Auto,
            gopath: &[],
            module_cache: "/r/mc",
            proxy: Proxy::Servers,
            dir: "/r/m/deep",
            patterns: &["."],
            tests: false,
        };
        let text = list(&files, &request).unwrap_err().to_string();
        assert!(
            text.starts_with("go.mod does not parse: /r/go.mod:3"),
            "{text}"
        );
    });
}

#[test]
fn a_file_is_named_by_the_shorter_of_its_paths() {
    limited(|| {
        // From `/r/m` the file is `../a.go`, as long as `/r/a.go`.
        let mut files = memory("/r", b"-- x.go --\npackage x\n");
        let above = b"-- go.mod --\nmodule example.com/r\n-- a.go --\npackage a\n\nimport \"\n";
        files.add("/r", above, true);
        let listing = listed(&files, "/r", "..").unwrap();
        let package = listing.packages.last().unwrap();
        let error = listing.error(package.error.unwrap()).unwrap();
        assert_eq!(&*error.pos, "/r/a.go:3:8");
    });
}

/// The import paths of what a module of the files `module` lists for
/// `.`, for the build `context`.
fn paths_of(module: &[u8], context: &Context, tests: bool) -> Vec<String> {
    let files = memory("", module);
    let listing = listed_for(&files, context, "", ".", tests).unwrap();
    let packages = listing.packages.iter();
    packages
        .map(|package| package.import_path.to_string())
        .collect()
}

#[test]
fn what_the_system_linker_links_needs_runtime_cgo() {
    limited(|| {
        let program: &[u8] = b"-- go.mod --\nmodule example.com/m\n-- main.go --\npackage main\n";
        let tested: &[u8] =
            b"-- go.mod --\nmodule example.com/m\n-- a.go --\npackage a\n-- a_test.go --\npackage a\n";
        // The recorder cannot ask for cgo on another system, so the
        // program and the test program of android are asked for here.
        let rows = [
            (program, "android", "arm", false, true),
            (program, "linux", "amd64", false, false),
            (tested, "android", "arm", true, true),
            (tested, "android", "arm", false, false),
            (tested, "linux", "amd64", true, false),
        ];
        for (module, goos, goarch, tests, wanted) in rows {
            let paths = paths_of(module, &build(goos, goarch, true), tests);
            let has_cgo = paths.iter().any(|path| path == "runtime/cgo");
            assert_eq!(has_cgo, wanted, "{goos}/{goarch}, tests {tests}: {paths:?}");
        }
    });
}

#[test]
fn what_only_a_test_program_imports_is_reached_from_testmain() {
    limited(|| {
        // Every record has the same GOROOT, so one without a package
        // that the test program imports is made here. The error is what
        // `go list -test` printed for such a GOROOT.
        let goroot = str::from_utf8(GOROOT).unwrap();
        let (before, deps) = goroot
            .split_once("-- src/testing/internal/testdeps/deps.go --\n")
            .unwrap();
        let (_, after) = deps.split_once("\n-- ").unwrap();
        let mut files = Memory::default();
        files.add("/goroot", format!("{before}-- {after}").as_bytes(), true);
        let module = b"-- go.mod --\nmodule example.com/m\n-- a.go --\npackage a\n-- a_test.go --\npackage a\n";
        files.add("/m", module, true);
        let context = build("linux", "amd64", false);
        let listing = listed_for(&files, &context, "", ".", true).unwrap();
        let mut packages = listing.packages.iter();
        let missing = packages
            .find(|package| *package.import_path == *"testing/internal/testdeps")
            .unwrap();
        let error = listing.error(missing.error.unwrap()).unwrap();
        assert_eq!(error.import_stack, ["testmain".into()]);
        assert_eq!(&*error.err, "cannot find package");
    });
}

#[test]
fn a_directory_with_a_line_break_in_its_name_is_refused() {
    limited(|| {
        let files = memory("/line\nbreak", MODULE);
        let listing = listed(&files, "/line\nbreak", "./lib").unwrap();
        let lib = listing.packages.last().unwrap();
        let error = listing.error(lib.error.unwrap()).unwrap();
        assert_eq!(
            &*error.err,
            "invalid package directory \"/line\\nbreak/m/lib\""
        );
    });
}
