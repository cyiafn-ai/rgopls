//! What a listing is asked for.

use gobuild::Context;
use gopath::{clean, is_abs, join};

/// The Go installation a listing is made for.
#[derive(Clone, Copy, Debug)]
pub struct Toolchain<'a> {
    /// GOROOT, an absolute and clean path.
    pub goroot: &'a str,
    /// The version without the `go` in front, such as `1.27.0`.
    pub version: &'a str,
    /// Whether the `go` command runs a newer toolchain where `go.mod`
    /// or `go.work` asks for one: GOTOOLCHAIN is `auto`, `path`, or a
    /// name of this toolchain followed by `+auto` or `+path`. With
    /// `local` it runs this one whatever the files say. A GOTOOLCHAIN
    /// that names another toolchain is not for a listing here.
    pub switches: bool,
}

/// Whether the `go` command works with modules: GO111MODULE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleMode {
    /// `on`, or not set: always.
    On,
    /// `auto`: where a `go.mod` or `go.work` file is in the working
    /// directory or above it.
    Auto,
    /// `off`: never.
    Off,
}

/// Which `go.work` file the `go` command works with: GOWORK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkFile<'a> {
    /// Not set, or `auto`: the nearest `go.work` file in the working
    /// directory or above it.
    Auto,
    /// `off`: none.
    Off,
    /// The file at this absolute path.
    At(&'a str),
}

/// Where the `go` command could get a module that the module cache
/// lacks: GOPROXY, as far as a listing depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proxy<'a> {
    /// A server, or anything this crate cannot look into. A caller
    /// says this too where GONOPROXY or GOPRIVATE is set, which make
    /// the `go` command ask the home of a module whatever GOPROXY
    /// says.
    Servers,
    /// `off`: nowhere.
    Off,
    /// One `file://` URL and nothing else: the directory it names, an
    /// absolute and clean path, with the escapes of the URL decoded.
    Dir(&'a str),
}

/// One call of `go list`, as gopls makes it: with `-e`, `-deps`,
/// `-compiled` and the fields gopls reads.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The Go installation.
    pub toolchain: Toolchain<'a>,
    /// What the build is for.
    pub context: &'a Context,
    /// GO111MODULE.
    pub modules: ModuleMode,
    /// GOWORK.
    pub work: WorkFile<'a>,
    /// The directories of GOPATH, absolute paths. They are looked at
    /// in a listing without modules, and for Go files on the command
    /// line.
    pub gopath: &'a [&'a str],
    /// The module cache, GOMODCACHE, an absolute and clean path.
    pub module_cache: &'a str,
    /// GOPROXY. It is looked at for a workspace alone, where the `go`
    /// command passes over a `go.mod` file that it cannot get as long
    /// as no import needs the graph.
    pub proxy: Proxy<'a>,
    /// The working directory, an absolute and clean path.
    pub dir: &'a str,
    /// The patterns, or the Go files that make one package.
    pub patterns: &'a [&'a str],
    /// Whether the tests of the packages that match are listed too:
    /// the flag `-test`.
    pub tests: bool,
}

impl Request<'_> {
    /// The absolute path of a path that may be relative to the working
    /// directory.
    pub(crate) fn absolute(&self, path: &str) -> String {
        if is_abs(path) {
            clean(path)
        } else {
            join(self.dir, path)
        }
    }

    /// The directory of the standard library.
    pub(crate) fn goroot_src(&self) -> String {
        join(self.toolchain.goroot, "src")
    }
}
