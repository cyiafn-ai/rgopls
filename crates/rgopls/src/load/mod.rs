//! The packages of a view as the `go` command lists them: the part of
//! `golang.org/x/tools/go/packages` that gopls's `packages.Load` runs
//! before it reads what was listed.

#[cfg(test)]
#[cfg(unix)]
mod tests;

use std::time::SystemTime;
use std::{fmt, thread};

use gosyntax::literal::quote;
use gotypes::Sizes;

use crate::duration;
use crate::gocommand::{Failure, Invocation, RELEASE_TAGS, Ran, Surroundings, version};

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
    /// What to list: patterns of packages.
    pub query: &'a [String],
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

impl Request<'_> {
    /// Runs `go <verb>` with `args`, behind the build flags if
    /// `flagged`, and with `more` as one more variable.
    fn run(&self, verb: &str, flagged: bool, args: &[&str], more: Option<(&str, &str)>) -> Ran {
        let flags = self.build_flags.iter().filter(|_| flagged);
        let args: Vec<&str> = flags
            .map(String::as_str)
            .chain(args.iter().copied())
            .collect();
        let env: Vec<(&str, &str)> = self.env.iter().copied().chain(more).collect();
        let invocation = Invocation {
            verb,
            args: &args,
            env: &env,
            dir: self.dir,
        };
        let Some(tell) = self.tell else {
            return self.host.run(&invocation, &never);
        };
        let seen = |name| self.host.seen(&invocation, name);
        let pwd = if self.dir.is_empty() {
            seen("PWD")
        } else {
            self.dir.to_owned()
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
        let start = (self.now)();
        let ran = self.host.run(&invocation, &never);
        let took = (self.now)().duration_since(start).unwrap_or_default();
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

    /// What `go list` prints for the query: `createDriverResponse` up
    /// to the output, which is `invokeGo`.
    fn packages(&self) -> Result<Vec<u8>, String> {
        let asked = self.run("list", false, &RELEASE_TAGS, Some(("GO111MODULE", "off")));
        let go = version(&asked.answer()?)?;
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
        args.extend(self.build_flags.iter().map(String::as_str));
        args.push("--");
        args.extend(self.query.iter().map(String::as_str));
        // As Go's `strings.HasSuffix`: `A.GO` names no file to it.
        let named_file = args.iter().any(|arg| arg.strip_suffix(".go").is_some());
        let ran = self.run("list", true, &args, None);
        listed(ran, named_file)
    }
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
/// Two commands run side by side, as in `goListDriver`: one asks for
/// the compiler and the processor, the other for the version of the
/// command and then for the packages.
///
/// # Errors
///
/// What `packages.Load` returns when a command fails: the failure to
/// tell the compiler and the processor first, whatever came of the
/// packages.
pub fn list(request: &Request<'_>) -> Result<Vec<u8>, String> {
    let (sizes, packages) = thread::scope(|scope| {
        let sizes = scope.spawn(|| request.sizes());
        let packages = request.packages();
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
