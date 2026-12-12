//! Comparisons with what the `go` command answered, recorded by
//! `tools/gofixtures`.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::sync::LazyLock;
use std::time::Duration;

use gobuild::Context;
use recorded::{compare_file_among, compare_within, within};

use super::{Entry, Files, Folder, Kind, ModuleMode, Proxy, Request, Toolchain, WorkFile, list};

mod edges;
mod godebug;
mod named;
mod outside;
mod toolchain;
mod workspace;

/// The made-up GOROOT that the recorder gave the `go` command.
const GOROOT: &[u8] = include_bytes!("testdata/goroot.txtar");

/// Go's answers for the seeds of the recorder with modules.
const SEEDS: &[u8] = include_bytes!("testdata/seeds.tsv");

/// Go's answers for the seeds of the recorder without modules.
const OUTSIDE: &[u8] = include_bytes!("testdata/outside.tsv");

/// Go's answers for the seeds of the recorder with packages in GOPATH.
const GOPATHS: &[u8] = include_bytes!("testdata/gopath.tsv");

/// Go's answers for the seeds of the recorder with a `go.work` file.
const WORKSPACES: &[u8] = include_bytes!("testdata/work.tsv");

/// Go's answers for the seeds of the recorder with Go files on the
/// command line.
const NAMED_FILES: &[u8] = include_bytes!("testdata/files.tsv");

/// Go's answers for the seeds of the recorder with `godebug` lines and
/// `//go:debug` lines.
const DEBUG_LINES: &[u8] = include_bytes!("testdata/godebug.tsv");

/// Go's answers for the seeds of the recorder with `replace` lines.
const REPLACED: &[u8] = include_bytes!("testdata/replace.tsv");

/// Go's answers for the seeds of the recorder with requirements under
/// a go line older than 1.17.
const UNPRUNED: &[u8] = include_bytes!("testdata/unpruned.tsv");

/// Go's answers for the seeds of the recorder with `retract`, `tool`
/// and `ignore` lines.
const OTHER_LINES: &[u8] = include_bytes!("testdata/lines.tsv");

/// Go's answers for the seeds of the recorder with `exclude` lines.
const EXCLUDED: &[u8] = include_bytes!("testdata/exclude.tsv");

/// Go's answers for the seeds of the recorder for the `go.mod` file of
/// a module that is no main module.
const DEPENDENCY_FILES: &[u8] = include_bytes!("testdata/depmod.tsv");

/// Go's answers for the seeds of `vendor.txt`: a main module with a
/// vendor directory.
const VENDORED: &[u8] = include_bytes!("testdata/vendor.tsv");

/// Where the recorder worked: its answers name the directory.
const WORK: &str = "/tmp/rgopls-golist";

/// How long a test waits for the crate. Each test takes a second or
/// two, and a mistake in a loop of the loader may make it endless.
const LIMIT: Duration = Duration::from_secs(60);

/// What `work` returns. The work runs on a thread of its own, so that
/// work that never ends fails the test instead of holding the gate.
pub fn limited<T, F>(work: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    within(LIMIT, work).expect("the work ends within the limit")
}

/// A file system in memory.
#[derive(Clone, Default)]
struct Memory {
    /// What each directory holds.
    dirs: HashMap<String, Folder>,
    /// What each file holds.
    files: HashMap<String, Vec<u8>>,
}

impl Memory {
    /// Notes the entry `path` in its directory, and that directory in
    /// the one above, up to the root.
    fn enter(&mut self, path: &str, kind: Kind) {
        let Some((dir, name)) = path.rsplit_once('/') else {
            return;
        };
        let dir = if dir.is_empty() { "/" } else { dir };
        let folder = self.dirs.entry(dir.into()).or_default();
        if folder.entries.iter().all(|entry| *entry.name != *name) {
            folder.entries.push(Entry {
                name: name.into(),
                kind,
            });
            folder
                .entries
                .sort_by(|one, other| one.name.cmp(&other.name));
        }
        if dir != "/" {
            self.enter(dir, Kind::Dir);
        }
    }

    /// Adds the files of a txtar archive under `root`. A path that ends
    /// in a slash is a directory. With `fresh` the files have just been
    /// written.
    fn add(&mut self, root: &str, archive: &[u8], fresh: bool) {
        for file in txtar::parse(archive).files {
            let path = format!("{root}/{}", file.name);
            if let Some(dir) = path.strip_suffix('/') {
                self.enter(dir, Kind::Dir);
                self.dirs.entry(dir.into()).or_default();
                continue;
            }
            self.enter(&path, Kind::File);
            let dir = path.rsplit_once('/').unwrap().0;
            self.dirs.get_mut(dir).unwrap().fresh = fresh;
            self.files.insert(path, file.data.into_owned());
        }
    }
}

impl Files for Memory {
    fn read_dir(&self, dir: &str) -> io::Result<Folder> {
        match self.dirs.get(dir) {
            Some(folder) => Ok(folder.clone()),
            None if self.files.contains_key(dir) => Err(ErrorKind::NotADirectory.into()),
            None => Err(ErrorKind::NotFound.into()),
        }
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| ErrorKind::NotFound.into())
    }
}

/// The made-up GOROOT, which no record changes.
static STANDARD: LazyLock<Memory> = LazyLock::new(|| {
    let mut memory = Memory::default();
    memory.add(&format!("{WORK}/goroot"), GOROOT, false);
    memory
});

/// The tags of a record, where `-` stands for none.
fn tags(list: &str) -> Vec<Box<str>> {
    list.split(',')
        .filter(|&tag| tag != "-" && !tag.is_empty())
        .map(Box::from)
        .collect()
}

/// What `go list` answers for a record: its exit code, its complaints
/// and the packages, or why the `go` command has to answer.
fn answer(input: &[u8]) -> String {
    let (head, archive) = input.split_at(input.iter().position(|&byte| byte == b'\n').unwrap() + 1);
    let words: Vec<&str> = str::from_utf8(head)
        .unwrap()
        .trim_end()
        .split('\t')
        .collect();
    let context = Context {
        goos: words[0].into(),
        goarch: words[1].into(),
        compiler: "gc".into(),
        cgo_enabled: words[2] == "cgo",
        release: 27,
        build_tags: tags(words[3]),
        tool_tags: tags(words[4]),
    };
    let mut memory = STANDARD.clone();
    let root = format!("{WORK}/k0");
    memory.add(&root, archive, words[5] == "new");
    // The recorder makes the working directory, also where no file of
    // the record is in it. It may be the directory of the files itself.
    let dir = gopath::join(&root, words[8]);
    memory.enter(&dir, Kind::Dir);
    memory.dirs.entry(dir.clone()).or_default();
    let goroot = format!("{WORK}/goroot");
    // The mode of a record is GO111MODULE, then GOWORK where it is set,
    // then GOPROXY where it is `off` or the directory `proxy` beside
    // the files.
    let (mode, goproxy) = words[7].split_once(",proxy=").unwrap_or((words[7], ""));
    let (mode, gowork) = mode.split_once(",work=").unwrap_or((mode, ""));
    let proxy_dir = format!("{root}/proxy");
    let request = Request {
        toolchain: Toolchain {
            goroot: &goroot,
            version: "1.27.0",
            switches: false,
        },
        context: &context,
        modules: match mode {
            "auto" => ModuleMode::Auto,
            "off" => ModuleMode::Off,
            _ => ModuleMode::On,
        },
        work: match gowork {
            "" => WorkFile::Auto,
            "off" => WorkFile::Off,
            file => WorkFile::At(file),
        },
        gopath: &[&format!("{root}/gopath"), &format!("{root}/gopath2")],
        module_cache: &format!("{root}/mc"),
        proxy: match goproxy {
            "off" => Proxy::Off,
            "dir" => Proxy::Dir(&proxy_dir),
            _ => Proxy::Servers,
        },
        dir: &dir,
        patterns: &words[9..],
        tests: words[6] == "test",
    };
    match list(&memory, &request) {
        Ok(listing) => format!("exit 0\n{}--\n{}", listing.warnings, listing.json()),
        Err(reason) => format!("needs go: {reason}"),
    }
}

#[test]
fn listings_agree_with_go_on_the_seeds() {
    assert_eq!(compare_within(LIMIT, SEEDS, answer), Ok(234));
}

#[test]
fn listings_agree_with_go_on_the_seeds_without_modules() {
    assert_eq!(compare_within(LIMIT, OUTSIDE, answer), Ok(41));
}

#[test]
fn listings_agree_with_go_on_the_seeds_in_gopath() {
    assert_eq!(compare_within(LIMIT, GOPATHS, answer), Ok(58));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_a_workspace() {
    assert_eq!(compare_within(LIMIT, WORKSPACES, answer), Ok(175));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_go_files() {
    assert_eq!(compare_within(LIMIT, NAMED_FILES, answer), Ok(79));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_godebug_lines() {
    assert_eq!(compare_within(LIMIT, DEBUG_LINES, answer), Ok(41));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_replace_lines() {
    assert_eq!(compare_within(LIMIT, REPLACED, answer), Ok(95));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_an_old_go_line() {
    assert_eq!(compare_within(LIMIT, UNPRUNED, answer), Ok(31));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_retract_tool_and_ignore_lines() {
    assert_eq!(compare_within(LIMIT, OTHER_LINES, answer), Ok(53));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_exclude_lines() {
    assert_eq!(compare_within(LIMIT, EXCLUDED, answer), Ok(57));
}

#[test]
fn listings_agree_with_go_on_the_seeds_for_go_mod_files_of_dependencies() {
    assert_eq!(compare_within(LIMIT, DEPENDENCY_FILES, answer), Ok(41));
}

#[test]
fn listings_agree_with_go_on_the_seeds_with_a_vendor_directory() {
    assert_eq!(compare_within(LIMIT, VENDORED, answer), Ok(54));
}

#[test]
fn listings_agree_with_go_on_recorded_fixtures() {
    let compared = compare_file_among("GOLIST_FIXTURES", answer);
    assert!(
        matches!(compared, Ok(None | Some(10_000..))),
        "{compared:?}"
    );
}
