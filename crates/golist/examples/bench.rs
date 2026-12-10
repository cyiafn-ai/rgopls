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
//! toolchain sets there, unless `BENCH_GOOS`, `BENCH_GOARCH`,
//! `BENCH_CGO` (`true` or `false`) and `BENCH_TOOL_TAGS` (tags with
//! spaces between) say otherwise. `GO111MODULE`, `GOPATH` and
//! `GOMODCACHE` are read as the `go` command reads them, so that
//! `tools/markerloads` can ask for the load that gopls asked the `go`
//! command for. `tools/gobench` times the `go` command on the same
//! arguments, with the same output.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write as _};

use gobuild::Context;
use golist::{Disk, ModuleMode, Proxy, Request, Toolchain, WorkFile, list};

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

/// What GOPROXY, whose value is `goproxy`, is to a listing. Whatever
/// might ask a server counts as one, and GONOPROXY and GOPRIVATE make
/// the `go` command ask the home of a module. A `file://` URL counts
/// as a directory where its path needs no decoding.
fn proxy(goproxy: &str) -> Proxy<'_> {
    let is_plain = |dir: &&str| !dir.contains(['%', '?', '#']);
    let dir = goproxy
        .strip_prefix("file://")
        .filter(|dir| gopath::is_abs(dir) && gopath::clean(dir) == *dir)
        .filter(is_plain);
    let is_direct = ["GONOPROXY", "GOPRIVATE"]
        .iter()
        .any(|name| env::var(name).is_ok_and(|value| !value.is_empty()));
    match (goproxy, dir) {
        _ if is_direct => Proxy::Servers,
        ("off", _) => Proxy::Off,
        (_, Some(dir)) => Proxy::Dir(dir),
        _ => Proxy::Servers,
    }
}

/// Whether the `go` command may switch toolchains with the GOTOOLCHAIN
/// setting `gotoolchain`.
fn switches(gotoolchain: &str) -> bool {
    matches!(gotoolchain.rsplit('+').next(), Some("auto" | "path"))
}

/// The module mode of the GO111MODULE setting `setting`.
fn module_mode(setting: &str) -> ModuleMode {
    match setting {
        "auto" => ModuleMode::Auto,
        "off" => ModuleMode::Off,
        _ => ModuleMode::On,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [mode, goroot, dir, patterns @ ..] = arguments.as_slice() else {
        return Err("usage: bench time|json <goroot> <dir> <patterns>".into());
    };
    let version = version(goroot)?;
    let minor = version.split('.').nth(1).unwrap_or_default();
    let setting = |name: &str, default: &str| env::var(name).unwrap_or_else(|_| default.to_owned());
    let tool_tags = env::var("BENCH_TOOL_TAGS").map_or_else(
        |_| TOOL_TAGS.into_iter().map(Box::from).collect(),
        |tags| tags.split_whitespace().map(Box::from).collect(),
    );
    let context = Context {
        goos: setting("BENCH_GOOS", "linux").into(),
        goarch: setting("BENCH_GOARCH", "amd64").into(),
        compiler: "gc".into(),
        cgo_enabled: setting("BENCH_CGO", "true") == "true",
        release: minor.parse()?,
        build_tags: Vec::new(),
        tool_tags,
    };
    let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
    let gopath = setting("GOPATH", "");
    let gopath: Vec<&str> = gopath.split(':').collect();
    let module_cache = env::var("GOMODCACHE")
        .or_else(|_| env::var("HOME").map(|home| format!("{home}/go/pkg/mod")))?;
    let work = setting("GOWORK", "");
    let goproxy = setting("GOPROXY", "");
    let request = Request {
        toolchain: Toolchain {
            goroot,
            version: &version,
            // GOROOT/go.env says `auto` where GOTOOLCHAIN is not set.
            switches: switches(&setting("GOTOOLCHAIN", "auto")),
        },
        context: &context,
        modules: module_mode(&setting("GO111MODULE", "")),
        work: match work.as_str() {
            "" | "auto" => WorkFile::Auto,
            "off" => WorkFile::Off,
            file => WorkFile::At(file),
        },
        gopath: &gopath,
        module_cache: &module_cache,
        proxy: proxy(&goproxy),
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
