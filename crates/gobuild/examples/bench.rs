//! Times `Package::import` on the directories named on the command line,
//! and prints one line per case in the form of the `stopwatch` crate.
//!
//! An argument is a directory, or a directory followed by `/...` for
//! every directory of the tree under it, taken as one case. The build is
//! linux on amd64 with cgo, Go 1.27, and no tags of the toolchain.
//!
//! `disk/<dir>` lists the directory, reads its sources and makes the
//! package. `memory/<dir>` does the same with the listing and the files
//! held in memory, which leaves the reading and deciding. `judge/<dir>`
//! makes the package from files that were scanned before, which is what
//! a second build, or a second look at an unchanged directory, costs. The
//! work of a case is the files and the declarations of its packages.
//! `imports/<dir>` finds what the module loader takes the directories to
//! import, from files that were scanned before, as the module index does.
//! Its work is the imports.
//!
//! `tools/gobench` is the same program for Go's `go/build`, with the
//! same output. It has no `judge`: `go/build` reads every file again.

use std::env;
use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::io;
use std::path::Path;

use gobuild::{Context, DirImports, Flavour, Package, Scanned};

/// A file of a directory, held in memory.
struct File {
    name: String,
    data: Vec<u8>,
}

/// A directory and its files that are no directories.
struct Dir {
    path: String,
    files: Vec<File>,
}

/// The build every case is for.
fn context() -> Context {
    Context {
        goos: "linux".into(),
        goarch: "amd64".into(),
        compiler: "gc".into(),
        cgo_enabled: true,
        release: 27,
        build_tags: Vec::new(),
        tool_tags: Vec::new(),
    }
}

/// Something a directory holds.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    name: String,
    /// Like Go, a link to a directory counts as one.
    is_dir: bool,
}

/// What `dir` holds, in the order of the names.
fn list(dir: &str) -> io::Result<Vec<Entry>> {
    let mut listed = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        listed.push(Entry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_dir: kind.is_dir() || (kind.is_symlink() && entry.path().is_dir()),
        });
    }
    listed.sort();
    Ok(listed)
}

/// Why `path` cannot be read, as text.
fn read(path: &str) -> Result<Vec<u8>, Box<str>> {
    fs::read(path).map_err(|error| error.to_string().into())
}

/// The work of a case: the files and the declarations of `package`.
const fn work(package: &Package) -> usize {
    package.files.len() + package.declarations.len()
}

/// Makes the package of `dir` from the disk.
fn from_disk(context: &Context, dir: &str) -> usize {
    let scanned: Vec<Scanned> = list(dir)
        .unwrap_or_default()
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| &entry.name)
        .filter_map(|name| Scanned::scan(name, || read(&format!("{dir}/{name}"))))
        .collect();
    work(&Package::import(context, Flavour::Build, dir, &scanned))
}

/// What the files of `dir` say, whatever the build.
fn scan(dir: &Dir) -> Vec<Scanned> {
    let scan = |file: &File| Scanned::scan(&file.name, || Ok(&file.data));
    dir.files.iter().filter_map(scan).collect()
}

/// Makes the package of `dir` from scanned files.
fn judge(context: &Context, dir: &Dir, scanned: &[Scanned]) -> usize {
    work(&Package::import(
        context,
        Flavour::Build,
        &dir.path,
        scanned,
    ))
}

/// Counts what the module loader takes `dir` to import.
fn imports(context: &Context, dir: &Dir, scanned: &[Scanned]) -> usize {
    DirImports::scan(context, Flavour::Index, &dir.path, scanned)
        .map_or(0, |found| found.imports.len() + found.test_imports.len())
}

/// Reads `path` into memory, and with `deep` every directory under it,
/// onto `dirs`.
fn load(path: &str, deep: bool, dirs: &mut Vec<Dir>) -> io::Result<()> {
    let mut files = Vec::new();
    let mut below = Vec::new();
    for Entry { name, is_dir } in list(path)? {
        let full = format!("{path}/{name}");
        if is_dir {
            below.push(full);
        } else if let Ok(data) = fs::read(&full) {
            files.push(File { name, data });
        }
    }
    dirs.push(Dir {
        path: path.to_owned(),
        files,
    });
    if deep {
        below.iter().try_for_each(|path| load(path, deep, dirs))?;
    }
    Ok(())
}

/// Times the cases of one argument.
fn measure(argument: &str) -> io::Result<()> {
    let (root, deep) = argument
        .strip_suffix("/...")
        .map_or((argument, false), |root| (root, true));
    let root = root.trim_end_matches('/');
    let mut dirs = Vec::new();
    load(root, deep, &mut dirs)?;
    let name = Path::new(root).file_name().unwrap_or_default();
    let name = name.to_string_lossy();
    let context = context();
    stopwatch::report(&format!("disk/{name}"), || {
        let from_disk = |dir: &Dir| from_disk(&context, black_box(&dir.path));
        dirs.iter().map(from_disk).sum()
    })?;
    stopwatch::report(&format!("memory/{name}"), || {
        let from_memory = |dir: &Dir| judge(&context, dir, &scan(black_box(dir)));
        dirs.iter().map(from_memory).sum()
    })?;
    let scanned: Vec<Vec<Scanned>> = dirs.iter().map(scan).collect();
    stopwatch::report(&format!("judge/{name}"), || {
        let pairs = dirs.iter().zip(black_box(&scanned));
        pairs
            .map(|(dir, scanned)| judge(&context, dir, scanned))
            .sum()
    })?;
    stopwatch::report(&format!("imports/{name}"), || {
        let pairs = dirs.iter().zip(black_box(&scanned));
        pairs
            .map(|(dir, scanned)| imports(&context, dir, scanned))
            .sum()
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    for argument in env::args().skip(1) {
        measure(&argument)?;
    }
    Ok(())
}
