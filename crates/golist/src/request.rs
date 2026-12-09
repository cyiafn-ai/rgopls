//! What a listing is asked for.

use gobuild::Context;
use gopath::join;

/// The Go installation a listing is made for.
#[derive(Clone, Copy, Debug)]
pub struct Toolchain<'a> {
    /// GOROOT, an absolute and clean path.
    pub goroot: &'a str,
    /// The version without the `go` in front, such as `1.27.0`.
    pub version: &'a str,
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
    /// The directories of GOPATH, absolute paths. They are looked at
    /// only in a listing without modules.
    pub gopath: &'a [&'a str],
    /// The module cache, GOMODCACHE, an absolute and clean path.
    pub module_cache: &'a str,
    /// The working directory, an absolute and clean path.
    pub dir: &'a str,
    /// The patterns.
    pub patterns: &'a [&'a str],
    /// Whether the tests of the packages that match are listed too:
    /// the flag `-test`.
    pub tests: bool,
}

impl Request<'_> {
    /// The directory of the standard library.
    pub(crate) fn goroot_src(&self) -> String {
        join(self.toolchain.goroot, "src")
    }
}
