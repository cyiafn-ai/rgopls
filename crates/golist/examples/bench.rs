//! Lists the packages of a directory through the disk as `go list`
//! does, and times that or prints the listing.
//!
//! `bench time <goroot> <dir> <patterns>` prints one line in the form of
//! the `stopwatch` crate. The case is the whole listing from nothing:
//! every directory is listed and every file is read each time. Its work
//! is the number of packages.
//!
//! `bench json <goroot> <dir> <patterns>` prints the packages as
//! `go list -e -deps -compiled -json=<fields>` prints them, to compare
//! with the `go` command by hand.
//!
//! The build is linux on amd64 with cgo and the tags that the Go 1.27
//! toolchain sets there. `tools/gobench` times the `go` command on the
//! same arguments, with the same output.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write as _};

use gobuild::Context;
use golist::{Disk, Request, Toolchain, list};

/// The tags that the Go 1.27 toolchain sets on linux/amd64.
const TOOL_TAGS: [&str; 8] = [
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "amd64.v1",
];

/// The version in the `VERSION` file of `goroot`, such as `1.27.0`.
fn version(goroot: &str) -> Result<String, Box<dyn Error>> {
    let file = fs::read_to_string(format!("{goroot}/VERSION"))?;
    let first = file.lines().next().unwrap_or_default();
    let version = first.strip_prefix("go").ok_or("VERSION names no release")?;
    Ok(version.to_owned())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [mode, goroot, dir, patterns @ ..] = arguments.as_slice() else {
        return Err("usage: bench time|json <goroot> <dir> <patterns>".into());
    };
    let version = version(goroot)?;
    let minor = version.split('.').nth(1).unwrap_or_default();
    let context = Context {
        goos: "linux".into(),
        goarch: "amd64".into(),
        compiler: "gc".into(),
        cgo_enabled: true,
        release: minor.parse()?,
        build_tags: Vec::new(),
        tool_tags: TOOL_TAGS.into_iter().map(Box::from).collect(),
    };
    let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
    let module_cache = env::var("GOMODCACHE")
        .or_else(|_| env::var("HOME").map(|home| format!("{home}/go/pkg/mod")))?;
    let request = Request {
        toolchain: Toolchain {
            goroot,
            version: &version,
        },
        context: &context,
        module_cache: &module_cache,
        dir,
        patterns: &patterns,
        tests: true,
    };
    if mode == "json" {
        let listing = list(&Disk::new(), &request)?;
        io::stderr().lock().write_all(listing.warnings.as_bytes())?;
        io::stdout().lock().write_all(listing.json().as_bytes())?;
        return Ok(());
    }
    let count = || list(&Disk::new(), &request).map_or(0, |listing| listing.packages.len());
    stopwatch::report(&format!("list/{dir}"), count)?;
    Ok(())
}
