//! The packages of a view as the `go` command lists them: the part of
//! `golang.org/x/tools/go/packages` that gopls's `packages.Load` runs
//! before it reads what was listed.

mod contains;
mod invoke;
mod native;
mod overlay;
mod package;
mod read;
mod refine;
#[cfg(test)]
#[cfg(unix)]
mod replay;
mod response;
mod roots;
mod same;
mod shown;
#[cfg(test)]
#[cfg(unix)]
mod tests;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;
use std::{fmt, thread};

use gosyntax::literal::quote;
use gotypes::Sizes;
use lsptypes::{Stream, TypeId};

use crate::duration;
use crate::gocommand::{Invocation, RELEASE_TAGS, Ran, Surroundings, version};

use contains::{Files, Found, Gathered};
use invoke::listed;
pub use native::Native;
use overlay::Overlaid;
pub use overlay::Unsaved;
pub use package::{ARGUMENTS, Listed, Module, Package, Problem};
pub use refine::{Import, Loaded};
#[cfg(test)]
#[cfg(unix)]
pub(crate) use replay::{Stage, module, problems, quotes, words, wrong};
use response::{Around, Response};
use roots::Roots;

/// Where a load tells of each command.
pub type Tell<'a> = &'a (dyn Fn(&str) + Sync);

/// One load: what `packages.Load` gets from gopls.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// What the commands start with.
    pub host: &'a Surroundings,
    /// The directory they run in: the root of the view.
    pub dir: &'a str,
    /// The variables they get on top of those of the server.
    pub env: &'a [(&'a str, &'a str)],
    /// The setting `buildFlags`.
    pub build_flags: &'a [String],
    /// What to list: patterns of packages, and behind `file=` the
    /// paths of files whose packages are wanted.
    pub query: &'a [String],
    /// The texts of the open files that are not saved, in the order
    /// of their paths, which the commands read in place of the files.
    pub unsaved: &'a [Unsaved<'a>],
    /// Where each command is told of when it starts and when it ends,
    /// for a view with the setting `verboseOutput`.
    pub tell: Option<Tell<'a>>,
    /// The clock that says how long a command took.
    pub now: fn() -> SystemTime,
    /// What lets `golist` list the packages in place of the `go`
    /// command, if it can for the view.
    pub native: Option<&'a Native>,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Request");
        shown.field("dir", &self.dir).field("env", &self.env);
        shown.field("build_flags", &self.build_flags);
        shown.field("query", &self.query).finish_non_exhaustive()
    }
}

/// The fields `go list` is asked for, by a `go` command that takes
/// such a list: what gopls's mode of loading needs.
const FIELDS: &str = concat!(
    "-json=Name,ImportPath,Error,Dir,GoFiles,IgnoredGoFiles,IgnoredOtherFiles,CFiles,",
    "CgoFiles,CXXFiles,MFiles,HFiles,FFiles,SFiles,SwigFiles,SwigCXXFiles,SysoFiles,",
    "TestGoFiles,XTestGoFiles,CompiledGoFiles,Export,DepOnly,Imports,ImportMap,",
    "TestImports,XTestImports,ForTest,DepsErrors,Module,EmbedFiles",
);

/// The arguments that ask for the processor and the compiler.
const SIZES: [&str; 4] = [
    "-f",
    "{{context.GOARCH}} {{context.Compiler}}",
    "--",
    "unsafe",
];

/// A request that nobody cancels: gopls loads the packages of a new
/// view whatever becomes of the request that made the view.
const fn never() -> bool {
    false
}

/// `arg` as Go's `cmdDebugStr` writes an argument: quoted if quoting
/// changes it or it has a space.
fn shown(arg: &str) -> String {
    let quoted = quote(arg);
    let plain = quoted.get(1..quoted.len() - 1) == Some(arg) && !arg.contains(' ');
    if plain { arg.to_owned() } else { quoted }
}

/// A load that is under way: what was asked, the texts written for
/// it, and what it found out once.
struct Load<'a> {
    request: &'a Request<'a>,
    /// What answers in place of the `go` command: only where the load
    /// has no build flags and no unsaved texts.
    native: Option<&'a Native>,
    /// Whether `golist` listed packages for the load, which it does
    /// only where the `go` command reads the module without fault: then
    /// the question for the sizes of types is answered here too.
    answered: AtomicBool,
    /// The flag that names the texts to a command, if there are any.
    overlay: Option<&'a str>,
    /// The directories whose packages have an import path by where
    /// they are, or why they are not known, once that was asked for.
    roots: OnceLock<Result<Roots, String>>,
}

impl Load<'_> {
    /// Runs `go <verb>` with `args`, behind the build flags unless
    /// the verb is `env` or the run asks for the release tags
    /// (`tags`), which it does without modules, or takes `instead`
    /// for what it printed. Either is told of the same way.
    fn run(&self, verb: &str, args: &[&str], tags: bool, instead: Option<Vec<u8>>) -> Ran {
        let request = self.request;
        let flagged = verb != "env" && !tags;
        let more = tags.then_some(("GO111MODULE", "off"));
        let flags = request.build_flags.iter().filter(|_| flagged);
        // The runner of go/packages puts the texts behind the build
        // flags, before everything the caller asks for.
        // `go env` takes neither.
        let overlay = self.overlay.filter(|_| verb != "env");
        let args: Vec<&str> = flags
            .map(String::as_str)
            .chain(overlay)
            .chain(args.iter().copied())
            .collect();
        let env: Vec<(&str, &str)> = request.env.iter().copied().chain(more).collect();
        let invocation = Invocation {
            verb,
            args: &args,
            env: &env,
            dir: request.dir,
        };
        let go = || {
            instead.map_or_else(
                || request.host.run(&invocation, &never),
                |out| Ran {
                    out,
                    err: Vec::new(),
                    failure: None,
                },
            )
        };
        let Some(tell) = request.tell else {
            return go();
        };
        let seen = |name| request.host.seen(&invocation, name);
        let pwd = if request.dir.is_empty() {
            seen("PWD")
        } else {
            request.dir.to_owned()
        };
        let words: Vec<String> = ["go", verb]
            .iter()
            .chain(&args)
            .map(|arg| shown(arg))
            .collect();
        let command = format!(
            "GOROOT={} GOPATH={} GO111MODULE={} GOPROXY={} PWD={pwd} {}",
            seen("GOROOT"),
            seen("GOPATH"),
            seen("GO111MODULE"),
            seen("GOPROXY"),
            words.join(" "),
        );
        tell(&format!("starting {command}"));
        let start = (request.now)();
        let ran = go();
        let took = (request.now)().duration_since(start).unwrap_or_default();
        let nanos = i64::try_from(took.as_nanos()).unwrap_or(i64::MAX);
        tell(&format!("{} for {command}", duration::format(nanos)));
        ran
    }

    /// The compiler and the processor the `go` command builds for:
    /// `getSizesForArgs`.
    fn sizes(&self) -> Result<(String, String), String> {
        let native = self
            .native
            .filter(|_| self.answered.load(Ordering::Relaxed))
            .map(|native| format!("{} gc\n", native.arch()).into_bytes());
        let ran = self.run("list", &SIZES, false, native);
        if let Some(error) = ran.friendly() {
            return Err(error);
        }
        let out = gounicode::lossy(&ran.out);
        let mut fields = out.split_whitespace();
        let (Some(arch), Some(compiler)) = (fields.next(), fields.next()) else {
            let err = gounicode::lossy(&ran.err);
            return Err(format!(
                "could not parse GOARCH and Go compiler in format \"<GOARCH> <compiler>\":\n\
                 stdout: <<{out}>>\nstderr: <<{err}>>"
            ));
        };
        Ok((compiler.to_owned(), arch.to_owned()))
    }

    /// The number after `go1.` of the release of the command, which
    /// a load asks for once.
    fn release(&self) -> Result<i64, String> {
        let native = self.native.map(|native| {
            let tags: Vec<String> = (1..=native.release())
                .map(|minor| format!("go1.{minor}"))
                .collect();
            format!("[{}]\n", tags.join(" ")).into_bytes()
        });
        let asked = self.run("list", &RELEASE_TAGS, true, native);
        version(&asked.answer()?)
    }

    /// What `go <verb>` with `args` prints, behind the build flags
    /// unless the verb is `env`: `invokeGo`.
    fn invoke(&self, verb: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        // As Go's `strings.HasSuffix`: `A.GO` names no file to it.
        let named_file = args.iter().any(|arg| arg.strip_suffix(".go").is_some());
        listed(self.run(verb, args, false, None), named_file)
    }

    /// The packages that `go list` lists for `words`, asked of a
    /// command of the release `go`: `createDriverResponse`.
    fn packages(&self, go: i64, words: &[&str]) -> Result<Response, String> {
        let fields = if go < 19 { "-json" } else { FIELDS };
        let mut args = vec![
            "-e",
            fields,
            "-compiled=true",
            "-test=true",
            "-export=false",
            "-deps=true",
            "-find=false",
            "-buildvcs=false",
        ];
        if go >= 21 {
            args.push("-pgo=off");
        }
        args.extend(self.request.build_flags.iter().map(String::as_str));
        args.push("--");
        args.extend(words);
        let more = self
            .request
            .env
            .iter()
            .rev()
            .find(|(name, _)| *name == "GOPROXY");
        let goproxy = more.map(|&(_, value)| value);
        let native = self
            .native
            .and_then(|native| native.list(self.request.dir, words, goproxy));
        let out = match native {
            Some(out) => {
                self.answered.store(true, Ordering::Relaxed);
                self.run("list", &args, false, Some(out)).out
            }
            None => self.invoke("list", &args)?,
        };
        let mut around = Around {
            go,
            dir: self.request.dir,
            path_of: &mut |dir| self.path_of(dir),
        };
        response::read(&out, &mut around)
    }

    /// `path` as an absolute, clean path: Go's `filepath.Abs`, which
    /// starts a path that is not absolute at the working directory of
    /// the server.
    fn absolute(&self, path: &str) -> Result<String, String> {
        if gopath::is_abs(path) {
            return Ok(gopath::clean(path));
        }
        let here = self.request.host.here();
        let here = here.ok_or("getwd: no such file or directory")?;
        Ok(gopath::join(&here.to_string_lossy(), path))
    }

    /// `path` as an absolute path the way a load makes one: as it is
    /// when it is absolute, and else from the directory of the load.
    fn within(&self, path: &str) -> Result<String, String> {
        if gopath::is_abs(path) {
            return Ok(path.to_owned());
        }
        self.absolute(&gopath::join(self.request.dir, path))
    }

    /// Asks the `go` command where packages have an import path by
    /// their directory: `determineRootDirs`. In a module those are
    /// the main modules and the modules that stand in for others,
    /// and else the `src` of each directory of `GOPATH`.
    fn ask_roots(&self) -> Result<Roots, String> {
        let env = self.invoke("env", &["-json", "GOMOD", "GOPATH"])?;
        let kind = TypeId::named("Go.Env").ok_or("rgopls: no type for the Go environment")?;
        let env = Stream::new(kind, &env).value();
        let env = env.map_err(|failure| failure.to_string())?;
        let variable = |name: &str| {
            let mut entries = env.root().entries();
            let found = entries.find(|(key, _)| *key == name);
            found.map_or("", |(_, value)| value.text())
        };
        if variable("GOMOD").is_empty() {
            return Roots::of_gopath(variable("GOPATH"), &|dir| self.absolute(dir));
        }
        // Outside a module `all` fails where no pattern does not.
        let modules = self.invoke("list", &["-m", "-json", "all"]);
        let modules = modules.or_else(|first| {
            let alone = self.invoke("list", &["-m", "-json"]);
            alone.or(Err(first))
        })?;
        Roots::of_modules(&modules, &|dir| self.within(dir))
    }

    /// The import path of the package in the directory `dir`, which
    /// `go list` named in place of a package: `getPkgPath`. The
    /// commands that tell are run once for a load.
    fn path_of(&self, dir: &str) -> Result<Option<String>, String> {
        let roots = self.roots.get_or_init(|| self.ask_roots());
        let roots = roots.as_ref().map_err(Clone::clone)?;
        Ok(roots.path_of(dir))
    }

    /// The packages of the query of the load, those of the patterns
    /// first and then those of the files.
    fn answer(&self) -> Result<Found, String> {
        let query = split(self.request.query)?;
        let go = self.release()?;
        let mut found = Gathered::default();
        if !query.patterns.is_empty() || self.request.query.is_empty() {
            found.add_all(self.packages(go, &query.patterns)?);
        }
        let unsaved: Vec<&str> = self.request.unsaved.iter().map(|&(path, _)| path).collect();
        let files = Files {
            list: &|words| self.packages(go, words),
            unsaved: &unsaved,
        };
        files.add_to(&mut found, &query.files, &|dir| self.within(dir))?;
        Ok(found.found())
    }
}

/// A query apart: the patterns for `go list`, and the files whose
/// packages are wanted.
#[derive(Debug, Default)]
struct Query<'a> {
    patterns: Vec<&'a str>,
    files: Vec<&'a str>,
}

/// Takes `query` apart as go/packages does: what stands before the
/// first `=` of a word says what the word asks for, if it is made of
/// small letters alone.
///
/// # Errors
///
/// A word that asks for something go/packages does not know.
fn split(query: &[String]) -> Result<Query<'_>, String> {
    let mut apart = Query::default();
    for word in query {
        match word.split_once('=') {
            Some(("file", path)) => apart.files.push(path),
            Some(("pattern", pattern)) => apart.patterns.push(pattern),
            Some((kind, _)) if !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase()) => {
                let (kind, word) = (quote(kind), quote(word));
                return Err(format!("invalid query type {kind} in query pattern {word}"));
            }
            Some(_) | None => apart.patterns.push(word),
        }
    }
    Ok(apart)
}

/// Loads the packages of `request` with the `go` command: what
/// `packages.Load` gives gopls.
///
/// The texts of the request are written for the commands first, and
/// removed when the load is over. Two commands run side by side, as in
/// `goListDriver`: one asks for the compiler and the processor, the
/// other for the version of the command and then for the packages.
///
/// # Errors
///
/// What `packages.Load` returns when a command fails or what it
/// prints cannot be read: the failure to tell the compiler and the
/// processor first, whatever came of the packages.
pub fn list(request: &Request<'_>) -> Result<Loaded, String> {
    let texts = Overlaid::write(request.host, request.unsaved)?;
    let load = Load {
        request,
        native: request
            .native
            .filter(|_| request.build_flags.is_empty() && request.unsaved.is_empty()),
        answered: AtomicBool::new(false),
        overlay: texts.as_ref().map(Overlaid::flag),
        roots: OnceLock::new(),
    };
    // Where `golist` may list the packages, the sizes are asked for
    // after them, because they are answered here only if it did.
    let (sizes, found) = if load.native.is_some() {
        let found = load.answer();
        (load.sizes(), found)
    } else {
        thread::scope(|scope| {
            let sizes = scope.spawn(|| load.sizes());
            let found = load.answer();
            let died = |_| "rgopls: the thread that asked for the sizes of types died".to_owned();
            (sizes.join().map_err(died).and_then(|sizes| sizes), found)
        })
    };
    let (compiler, arch) = sizes?;
    let found = found?;
    let Some(sizes) = Sizes::of(&compiler, &arch) else {
        let (compiler, arch) = (quote(&compiler), quote(&arch));
        return Err(format!(
            "can't determine type sizes for compiler {compiler} on GOARCH {arch}"
        ));
    };
    Ok(refine::refine(found, sizes))
}
