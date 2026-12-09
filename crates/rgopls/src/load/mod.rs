//! The packages of a view as the `go` command lists them: the part of
//! `golang.org/x/tools/go/packages` that gopls's `packages.Load` runs
//! before it reads what was listed.

mod overlay;
#[cfg(test)]
#[cfg(unix)]
mod tests;

use std::time::SystemTime;
use std::{fmt, thread};

use gosyntax::literal::quote;
use gotypes::Sizes;

use crate::duration;
use crate::gocommand::{Failure, Invocation, RELEASE_TAGS, Ran, Surroundings, version};

use overlay::Overlaid;
pub use overlay::Unsaved;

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

/// A load that is under way: what was asked, and the texts written
/// for it.
struct Load<'a> {
    request: &'a Request<'a>,
    /// The flag that names the texts to a command, if there are any.
    overlay: Option<&'a str>,
}

impl Load<'_> {
    /// Runs `go <verb>` with `args`, behind the build flags if
    /// `flagged`, and with `more` as one more variable.
    fn run(&self, verb: &str, flagged: bool, args: &[&str], more: Option<(&str, &str)>) -> Ran {
        let request = self.request;
        let flags = request.build_flags.iter().filter(|_| flagged);
        // The runner of go/packages puts the texts behind the build
        // flags, before everything the caller asks for.
        let args: Vec<&str> = flags
            .map(String::as_str)
            .chain(self.overlay)
            .chain(args.iter().copied())
            .collect();
        let env: Vec<(&str, &str)> = request.env.iter().copied().chain(more).collect();
        let invocation = Invocation {
            verb,
            args: &args,
            env: &env,
            dir: request.dir,
        };
        let Some(tell) = request.tell else {
            return request.host.run(&invocation, &never);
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
        let ran = request.host.run(&invocation, &never);
        let took = (request.now)().duration_since(start).unwrap_or_default();
        let nanos = i64::try_from(took.as_nanos()).unwrap_or(i64::MAX);
        tell(&format!("{} for {command}", duration::format(nanos)));
        ran
    }

    /// The compiler and the processor the `go` command builds for:
    /// `getSizesForArgs`.
    fn sizes(&self) -> Result<(String, String), String> {
        let ran = self.run("list", true, &SIZES, None);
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
        let asked = self.run("list", false, &RELEASE_TAGS, Some(("GO111MODULE", "off")));
        version(&asked.answer()?)
    }

    /// What `go list` prints for `patterns`, asked of a command of
    /// the release `go`: `createDriverResponse` up to the output,
    /// which is `invokeGo`.
    fn packages(&self, go: i64, patterns: &[&str]) -> Result<Vec<u8>, String> {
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
        args.extend(patterns);
        // As Go's `strings.HasSuffix`: `A.GO` names no file to it.
        let named_file = args.iter().any(|arg| arg.strip_suffix(".go").is_some());
        let ran = self.run("list", true, &args, None);
        listed(ran, named_file)
    }

    /// What `go list` prints for the package of the file at `path`,
    /// asked of a command of the release `go`: `runContainsQueries`
    /// for one file. The directory of the file is listed, and if that
    /// fails, lists nothing or lists one package without Go files
    /// that has an error, the file itself. A file that the command
    /// lists nothing for is a package of its own.
    fn package_of(&self, go: i64, path: &str) -> Result<Vec<u8>, String> {
        let dir = gopath::dir(path);
        let of_dir = self.packages(go, &[&dir]);
        if of_dir.as_ref().is_ok_and(|out| !lacks_file(out)) {
            return of_dir;
        }
        let Ok(mut out) = self.packages(go, &[path]) else {
            // The first error counts, and none is none.
            return of_dir.map(|_| Vec::new());
        };
        if out.trim_ascii().is_empty() {
            out = alone(path);
        }
        Ok(out)
    }

    /// What `go list` prints for the query of the load, the patterns
    /// first and then the files.
    fn answer(&self) -> Result<Vec<u8>, String> {
        let query = split(self.request.query)?;
        let go = self.release()?;
        let mut out = if !query.patterns.is_empty() || self.request.query.is_empty() {
            self.packages(go, &query.patterns)?
        } else {
            Vec::new()
        };
        for path in query.files {
            out.extend(self.package_of(go, path)?);
        }
        Ok(out)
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

/// Whether `out`, what `go list` printed for the directory of a file,
/// has no package for the file: it holds nothing, or one package that
/// has an error and no Go files.
fn lacks_file(out: &[u8]) -> bool {
    if out.trim_ascii().is_empty() {
        return true;
    }
    // Two packages are two JSON values, which do not parse as one.
    let Ok(package) = json::parse(out) else {
        return false;
    };
    let has = |name: &str| {
        package
            .get(name)
            .is_some_and(|value| *value != json::Value::Null)
    };
    let files = package.get("GoFiles").and_then(json::Value::as_array);
    has("Error") && files.is_none_or(<[json::Value<'_>]>::is_empty)
}

/// The package that go/packages makes up of the file at `path` alone,
/// as `go list` would print it.
fn alone(path: &str) -> Vec<u8> {
    let path = quote(path);
    format!(r#"{{"ImportPath": "command-line-arguments","GoFiles": [{path}]}}"#).into_bytes()
}

/// A package that stands for an error of the `go` command, as
/// `invokeGo` writes one: `go list -e` should have listed it.
fn stand_in(path: &str, stderr: &str) -> Vec<u8> {
    let error = quote(stderr.trim_matches('\n'));
    let path = quote(path);
    format!(r#"{{"ImportPath": {path},"Incomplete": true,"Error": {{"Pos": "","Err": {error}}}}}"#)
        .into_bytes()
}

/// Whether Go takes `ch` for a character of an import path.
fn in_package_path(ch: char) -> bool {
    const OTHER: &str = "!\"#$%&'()*,:;<=>?[\\]^`{|}\u{fffd}";
    ch != ' ' && gounicode::is_print(ch) && !OTHER.contains(ch)
}

/// What `go list` listed, from a run `ran` of it: the second half of
/// `invokeGo`, which takes many a failure for an answer. `named_file`
/// says whether an argument named a Go file.
fn listed(ran: Ran, named_file: bool) -> Result<Vec<u8>, String> {
    const ARGUMENTS: &str = "command-line-arguments";
    const NO_DIRECTORY: &str = "no such directory";
    let Some(failure) = &ran.failure else {
        return Ok(ran.out);
    };
    if *failure == Failure::Missing {
        let missing = "executable file not found in $PATH";
        return Err(format!("'go list' driver requires 'go', but {missing}"));
    }
    if !failure.ended() {
        return Err(format!("couldn't run 'go': {}", failure.raw()));
    }
    let stderr = gounicode::lossy(&ran.err);
    let says = |text: &str| stderr.contains(text);
    let friendly = || ran.friendly().unwrap_or_default();
    if says("flag provided but not defined") {
        let raw = failure.raw();
        return Err(format!("unsupported version of go: {raw}: {stderr}"));
    }
    if says("unexpected directory layout") || says("go: no such tool") {
        return Err(friendly());
    }
    // An error of the C compiler under the name of a package, or of
    // pkg-config: the packages are listed all the same.
    if let Some(message) = stderr.strip_prefix("# ") {
        let after = message.trim_start_matches(in_package_path);
        if after.starts_with('\n') || message.starts_with("pkg-config") {
            return Ok(ran.out);
        }
    }
    if says("named files must be .go files") || says("named files must all be in one directory") {
        return Ok(stand_in(ARGUMENTS, &stderr));
    }
    if let Some((_, rest)) = stderr.split_once(NO_DIRECTORY) {
        return Ok(stand_in(rest.trim(), &stderr));
    }
    let nowhere = [
        "no such file or directory",
        "The system cannot find the file specified",
        "The system cannot find the path specified",
        "outside available modules",
        "outside module root",
    ];
    if nowhere.iter().any(|text| says(text)) {
        return Ok(stand_in(ARGUMENTS, &stderr));
    }
    if says("no Go files in") {
        if !ran.out.is_empty() {
            return Ok(ran.out);
        }
        // The path of the package stands before the first colon.
        let built = stderr.strip_prefix("go build ");
        let path = built.and_then(|rest| rest.split_once(':'));
        return Ok(stand_in(path.map_or("", |(path, _)| path), &stderr));
    }
    if named_file {
        Ok(ran.out)
    } else {
        Err(friendly())
    }
}

/// Lists the packages of `request` with the `go` command and returns
/// what it printed: one JSON object for each package.
///
/// The texts of the request are written for the commands first, and
/// removed when the load is over. Two commands run side by side, as in `goListDriver`: one asks for
/// the compiler and the processor, the other for the version of the
/// command and then for the packages.
///
/// # Errors
///
/// What `packages.Load` returns when a command fails: the failure to
/// tell the compiler and the processor first, whatever came of the
/// packages.
pub fn list(request: &Request<'_>) -> Result<Vec<u8>, String> {
    let texts = Overlaid::write(request.host, request.unsaved)?;
    let load = Load {
        request,
        overlay: texts.as_ref().map(Overlaid::flag),
    };
    let (sizes, packages) = thread::scope(|scope| {
        let sizes = scope.spawn(|| load.sizes());
        let packages = load.answer();
        (sizes.join(), packages)
    });
    let died = |_| "rgopls: the thread that asked for the sizes of types died".to_owned();
    let (compiler, arch) = sizes.map_err(died)??;
    let packages = packages?;
    if Sizes::of(&compiler, &arch).is_none() {
        let (compiler, arch) = (quote(&compiler), quote(&arch));
        return Err(format!(
            "can't determine type sizes for compiler {compiler} on GOARCH {arch}"
        ));
    }
    Ok(packages)
}
