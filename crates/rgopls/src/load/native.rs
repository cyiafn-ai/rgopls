//! Loads that `golist` answers in place of the `go` command, where it
//! answers as the command does.

use gobuild::Context;
use std::io;

use golist::{
    Compiled, Disk, Entry, Files, Folder, Kind, ModuleMode, Proxy, Request as Listed, TESTMAIN,
    Toolchain, WorkFile,
};
use lsptypes::{Stream, TypeId};

use super::Unsaved;

use crate::gocommand::{Invocation, Surroundings};
use crate::views::GoEnv;

/// The release of the `go` command that `golist` answers for.
const RELEASE: &str = "go1.27";

/// The variables of the Go environment that a listing depends on,
/// besides those of the view's own Go environment.
const ASKED: [&str; 13] = [
    "GOROOT",
    "GOVERSION",
    "GOOS",
    "GOARCH",
    "GOFLAGS",
    "CGO_ENABLED",
    "GOPROXY",
    "GONOPROXY",
    "GOPRIVATE",
    "GOINSECURE",
    "GOPATH",
    "GOMODCACHE",
    "GOCACHE",
];

/// Where a module that the module cache lacks could come from, as
/// `golist::Proxy` without the borrow.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Reach {
    /// A server, or anything that is not looked into.
    Servers,
    /// Nowhere.
    Off,
    /// One directory.
    Dir(String),
}

/// What the `go` command of a view builds with, asked once: what
/// `golist` needs to list packages as that command does.
#[derive(Clone, Debug)]
pub struct Native {
    /// GOROOT.
    goroot: String,
    /// The version of the toolchain without `go`, such as `1.27.0`.
    version: String,
    /// The build.
    context: Context,
    /// The directories of GOPATH.
    gopath: Vec<String>,
    /// GOMODCACHE.
    module_cache: String,
    /// The file that stands for the program that runs tests, in
    /// GOCACHE as the `go` command's is.
    testmain: String,
    /// GOPROXY, GONOPROXY, GOPRIVATE and GOINSECURE as a listing sees
    /// them.
    reach: Reach,
    /// GO111MODULE.
    modules: ModuleMode,
    /// GOWORK, where it is set to a file.
    work: Option<String>,
    /// Whether GOWORK is `off`.
    work_off: bool,
    /// Whether GOTOOLCHAIN lets the `go` command switch toolchains.
    switches: bool,
}

/// Where GOPROXY `goproxy` lets the `go` command look, with `direct`
/// saying that GONOPROXY, GOPRIVATE or GOINSECURE is set.
fn reach(goproxy: &str, direct: bool) -> Reach {
    let dir = goproxy
        .strip_prefix("file://")
        .filter(|dir| gopath::is_abs(dir) && gopath::clean(dir) == *dir)
        .filter(|dir| !dir.contains(['%', '?', '#']));
    match (goproxy, dir) {
        _ if direct => Reach::Servers,
        ("off", _) => Reach::Off,
        (_, Some(dir)) => Reach::Dir(dir.to_owned()),
        _ => Reach::Servers,
    }
}

/// The module mode of GO111MODULE `setting`, if `golist` knows it.
fn module_mode(setting: &str) -> Option<ModuleMode> {
    match setting {
        "" | "on" => Some(ModuleMode::On),
        "auto" => Some(ModuleMode::Auto),
        "off" => Some(ModuleMode::Off),
        _ => None,
    }
}

/// The first line of `GOROOT/VERSION`, where GOROOT is `goroot`.
fn version_file(goroot: &str) -> Option<String> {
    let text = std::fs::read_to_string(gopath::join(goroot, "VERSION")).ok()?;
    text.lines().next().map(str::to_owned)
}

/// Runs `go <verb> <args>` in `dir` with `env`, the toolchain of the
/// view and without modules, and returns what it printed.
fn asked(
    host: &Surroundings,
    dir: &str,
    env: &[(&str, &str)],
    verb: &str,
    args: &[&str],
) -> Option<Vec<u8>> {
    let env: Vec<(&str, &str)> = env
        .iter()
        .copied()
        .chain([("GOTOOLCHAIN", "local"), ("GO111MODULE", "off")])
        .collect();
    let invocation = Invocation {
        verb,
        args,
        env: &env,
        dir,
    };
    host.run(&invocation, &|| false).answer().ok()
}

/// The tags that the toolchain sets, as the `go` command in `dir` with
/// `vars` tells them.
fn tool_tags(host: &Surroundings, dir: &str, vars: &[(&str, &str)]) -> Option<Vec<Box<str>>> {
    let args = ["-e", "-f", "{{context.ToolTags}}", "--", "unsafe"];
    let tags = String::from_utf8(asked(host, dir, vars, "list", &args)?).ok()?;
    let tags = tags.trim().strip_prefix('[')?.strip_suffix(']')?;
    Some(tags.split_whitespace().map(Box::from).collect())
}

/// Whether the variables `vars` of a view set GOOS to `windows`, which
/// `golist` does not list for. Such a variable wins over every other
/// source of GOOS, so the command need not be asked.
fn for_windows(vars: &[(&str, &str)]) -> bool {
    vars.iter()
        .any(|&(name, value)| name == "GOOS" && value == "windows")
}

/// The variables `ASKED` as the `go` command tells them, in order.
fn told(out: &[u8]) -> Option<Vec<String>> {
    let kind = TypeId::named("Go.Env")?;
    let env = Stream::new(kind, out).value().ok()?;
    let value = |name: &str| {
        let mut entries = env.root().entries();
        let found = entries.find(|(key, _)| *key == name);
        found.map(|(_, value)| value.text().to_owned())
    };
    ASKED.iter().map(|name| value(name)).collect()
}

/// The disk as the `go` command sees it with `-overlay`: Go's `fsys`
/// for texts of Go files whose directories are on disk. A directory
/// with such a text is fresh, because the file that the command reads
/// in its place was written for the load.
struct Overlay<'a> {
    /// The disk.
    disk: Disk,
    /// The texts, in the order of their paths.
    unsaved: &'a [Unsaved<'a>],
}

impl Overlay<'_> {
    /// The text that stands in for the file `path`. Of two texts for one
    /// path the last counts, as for Go's reading of the JSON.
    fn text(&self, path: &str) -> Option<&[u8]> {
        let found = self.unsaved.iter().rev().find(|(at, _)| *at == path);
        found.map(|&(_, text)| text)
    }
}

impl Files for Overlay<'_> {
    fn read_dir(&self, dir: &str) -> io::Result<Folder> {
        let mut folder = self.disk.read_dir(dir)?;
        for &(path, _) in self.unsaved {
            let Some((parent, name)) = path.rsplit_once('/') else {
                continue;
            };
            if parent != dir && !(parent.is_empty() && dir == "/") {
                continue;
            }
            folder.fresh = true;
            // A file on disk of that name, a link too, gives way.
            let entries = &mut folder.entries;
            let at = match entries.binary_search_by(|entry| (*entry.name).cmp(name)) {
                Ok(at) => {
                    entries.remove(at);
                    at
                }
                Err(at) => at,
            };
            let kind = Kind::File;
            entries.insert(
                at,
                Entry {
                    name: name.into(),
                    kind,
                },
            );
        }
        Ok(folder)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.text(path)
            .map_or_else(|| self.disk.read(path), |text| Ok(text.to_vec()))
    }
}

impl Native {
    /// What the `go` command of the view whose folder has the Go
    /// environment `env` builds with, when it runs in `dir` with the
    /// variables `vars` on top of those of `host`, if `golist` can
    /// answer for it: the toolchain of GOROOT is Go 1.27, GOFLAGS is
    /// empty and GOWORK names no relative path. Nothing is asked of a
    /// command whose GOROOT does not hold such a toolchain, which is
    /// every command that stands in for the `go` command in a test.
    #[must_use]
    pub fn probe(
        host: &Surroundings,
        dir: &str,
        vars: &[(&str, &str)],
        env: &GoEnv,
    ) -> Option<Self> {
        let named = version_file(&env.goroot)?;
        named.strip_prefix(RELEASE)?.strip_prefix('.')?;
        (!for_windows(vars)).then_some(())?;
        let mut args = vec!["-json"];
        args.extend(ASKED);
        let values = told(&asked(host, dir, vars, "env", &args)?)?;
        let get = |name: &str| {
            ASKED
                .iter()
                .position(|asked| *asked == name)
                .and_then(|at| values.get(at))
                .cloned()
                .unwrap_or_default()
        };
        let (goroot, goversion, goos) = (get("GOROOT"), get("GOVERSION"), get("GOOS"));
        let version = goversion.split_whitespace().next()?.strip_prefix("go")?;
        let invocation = Invocation {
            verb: "list",
            args: &[],
            env: vars,
            dir,
        };
        let work = host.seen(&invocation, "GOWORK");
        let modules = module_mode(&host.seen(&invocation, "GO111MODULE"))?;
        let fits = goroot == env.goroot
            && goversion.starts_with(&format!("{RELEASE}."))
            && get("GOFLAGS").is_empty()
            && goos != "windows"
            && (work.is_empty() || matches!(&*work, "auto" | "off") || gopath::is_abs(&work));
        if !fits {
            return None;
        }
        let tool_tags = tool_tags(host, dir, vars)?;
        let release = RELEASE.strip_prefix("go1.")?.parse().ok()?;
        let direct = ["GONOPROXY", "GOPRIVATE", "GOINSECURE"]
            .iter()
            .any(|name| !get(name).is_empty());
        Some(Self {
            context: Context {
                goos: goos.into(),
                goarch: get("GOARCH").into(),
                compiler: "gc".into(),
                cgo_enabled: get("CGO_ENABLED") == "1",
                release,
                build_tags: Vec::new(),
                tool_tags,
            },
            version: version.to_owned(),
            gopath: get("GOPATH").split(':').map(str::to_owned).collect(),
            testmain: gopath::join(&get("GOCACHE"), "testmain.go"),
            module_cache: get("GOMODCACHE"),
            reach: reach(&get("GOPROXY"), direct),
            modules,
            work_off: work == "off",
            work: Some(work).filter(|work| gopath::is_abs(work)),
            switches: matches!(env.gotoolchain.rsplit('+').next(), Some("auto" | "path")),
            goroot,
        })
    }

    /// The number after `go1.` of the release of the command.
    #[must_use]
    pub fn release(&self) -> i64 {
        i64::from(self.context.release)
    }

    /// The processor the command builds for.
    #[must_use]
    pub fn arch(&self) -> &str {
        &self.context.goarch
    }

    /// Whether `golist` reads the texts `unsaved` as the command does:
    /// each stands in for a Go file outside GOROOT and the module cache,
    /// at an absolute, clean path in a directory that is on disk.
    fn reads(&self, unsaved: &[Unsaved<'_>]) -> bool {
        let inside = |path: &str, root: &str| {
            path.strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        unsaved.iter().all(|&(path, _)| {
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension == "go")
                && gopath::is_abs(path)
                && gopath::clean(path) == path
                && !inside(path, &self.goroot)
                && !inside(path, &self.module_cache)
                && std::fs::metadata(if parent.is_empty() { "/" } else { parent })
                    .is_ok_and(|facts| facts.is_dir())
        })
    }

    /// What `go list` prints for `patterns` in `dir` with the unsaved
    /// texts `unsaved`, where `golist` answers as the command does, with
    /// GOPROXY `goproxy` where a load sets it. A package outside GOROOT
    /// with files that the `cgo` tool makes is left to the command,
    /// which may refuse one.
    #[must_use]
    pub fn list(
        &self,
        dir: &str,
        patterns: &[&str],
        unsaved: &[Unsaved<'_>],
        goproxy: Option<&str>,
    ) -> Option<Vec<u8>> {
        if !self.reads(unsaved) {
            return None;
        }
        let gopath: Vec<&str> = self.gopath.iter().map(String::as_str).collect();
        let reach = goproxy.map_or_else(
            || self.reach.clone(),
            |goproxy| reach(goproxy, self.reach == Reach::Servers && goproxy != "off"),
        );
        let request = Listed {
            toolchain: Toolchain {
                goroot: &self.goroot,
                version: &self.version,
                switches: self.switches,
            },
            context: &self.context,
            modules: self.modules,
            work: match (&self.work, self.work_off) {
                (Some(file), _) => WorkFile::At(file),
                (None, true) => WorkFile::Off,
                (None, false) => WorkFile::Auto,
            },
            gopath: &gopath,
            module_cache: &self.module_cache,
            proxy: match &reach {
                Reach::Servers => Proxy::Servers,
                Reach::Off => Proxy::Off,
                Reach::Dir(dir) => Proxy::Dir(dir),
            },
            dir,
            patterns,
            tests: true,
        };
        let files = Overlay {
            disk: Disk::new(),
            unsaved,
        };
        let listing = golist::list(&files, &request).ok()?;
        let goroot = gopath::join(&self.goroot, "src");
        let in_goroot = |dir: &str| {
            dir.strip_prefix(&*goroot)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let made = |package: &golist::Package| {
            package.compiled == Compiled::Cgo && !in_goroot(&package.dir)
        };
        if listing.packages.iter().any(made) {
            return None;
        }
        let (mut stands, mut testmain) = (String::new(), String::new());
        json::write_str(&mut stands, TESTMAIN);
        json::write_str(&mut testmain, &self.testmain);
        Some(listing.json().replace(&stands, &testmain).into_bytes())
    }
}
