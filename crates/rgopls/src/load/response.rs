//! What `go list` printed, read as go/packages' `createDriverResponse`
//! reads it: one package after the other, each made into a `Package`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::iter;
use std::ops::Range;

use gopath::Base;
use gosyntax::literal::quote;
use lsptypes::{Stream, TypeId};

use super::package::{Listed, Package, Problem};
use super::read::{Json, field};
use super::{same, shown};

/// A package with what it imports: for each import path, as the
/// source spells it, the ID of the package it names. The paths are in
/// order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub package: Package,
    pub imports: Vec<(String, String)>,
}

/// What one run of `go list` gave: the packages in the order of their
/// IDs, and the IDs of those that were asked for, in the order the
/// command listed them. An ID can stand there twice.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub packages: Vec<Node>,
    pub roots: Vec<String>,
}

/// The import path of a directory that `go list` named in place of a
/// package, if the directory is in a module or under `GOPATH`, or the
/// error of the commands that find out.
pub type PathOf<'a> = &'a mut dyn FnMut(&str) -> Result<Option<String>, String>;

/// What reading needs to know of the load.
pub struct Around<'a> {
    /// The number after `go1.` of the release of the command.
    pub go: i64,
    /// The directory the commands run in.
    pub dir: &'a str,
    /// The import path of a directory.
    pub path_of: PathOf<'a>,
}

/// What is kept of a package that was read, for when the command
/// lists its import path again.
struct Seen {
    /// Its place among the packages.
    at: usize,
    /// Where its text stands in what the command printed.
    text: Range<usize>,
    /// Its error.
    error: Option<Listed>,
}

/// The packages read so far.
#[derive(Default)]
struct Reading {
    nodes: Vec<Node>,
    seen: HashMap<String, Seen>,
    roots: Vec<String>,
    /// Errors that belong to the package that imports the one they
    /// stand on, behind the ID of the importer.
    bubbled: Vec<Bubbled>,
}

/// An error that belongs to the package that imports the one it
/// stands on.
struct Bubbled {
    /// The ID of the importer.
    importer: String,
    problem: Problem,
}

/// `files` as absolute paths: Go's `absJoin`, which leaves a file
/// that is absolute as it is and joins another to `dir`.
fn joined<'t>(dir: &Base<'_>, files: impl Iterator<Item = &'t str>) -> Vec<String> {
    let absolute = |file: &str| {
        if gopath::is_abs(file) {
            file.to_owned()
        } else {
            dir.join(file)
        }
    };
    files.map(absolute).collect()
}

/// The error of a package with cgo files for which `go list` printed
/// no file of cgo's making, with the errors of its dependencies.
fn without_cgo(name: &str, deps: &[Listed]) -> Problem {
    let mut msg = format!(
        "go list failed to return CompiledGoFiles for {}.\n",
        quote(name)
    );
    for error in deps {
        msg.push_str(error.err.trim());
        msg.push('\n');
    }
    msg.push_str(
        "This may indicate failure to perform cgo processing; \
         try building at the command line. See https://golang.org/issue/38990.",
    );
    Problem {
        pos: String::new(),
        msg,
    }
}

/// The files of a package and what cgo makes of them.
struct Sources {
    /// Its Go files.
    go_files: Vec<String>,
    /// The files the compiler gets.
    compiled: Vec<String>,
    /// The error when cgo made nothing.
    errors: Vec<Problem>,
}

/// The files of the package `json` with the ID `id` in the directory
/// `dir`, whose dependencies have the errors `deps`.
fn sources(json: Json<'_, '_>, id: &str, dir: &Base<'_>, deps: &[Listed]) -> Sources {
    let plain = json.list(field::GO_FILES);
    let cgo = json.list(field::CGO_FILES);
    let has_cgo = cgo.len() != 0;
    let listed = plain.len();
    let go_files = joined(dir, plain.chain(cgo));
    let mut compiled = joined(dir, json.list(field::COMPILED_GO_FILES));
    let mut errors = Vec::new();
    if has_cgo {
        // The file of cgo's definitions comes after as many files as
        // the package has Go files without cgo.
        if let Some(types) = json.list(field::COMPILED_GO_FILES).nth(listed) {
            let first = iter::once(types.to_owned());
            compiled = first.chain(go_files.iter().cloned()).collect();
        } else {
            compiled.clear();
            errors.push(without_cgo(json.text(field::NAME), deps));
        }
    }
    // Assembly and C stand among them, and a file without an
    // extension is one of the build cache.
    compiled.retain(|file| matches!(gopath::ext(file), ".go" | ""));
    let pkg_path = id.split(' ').next().unwrap_or_default();
    if pkg_path == "unsafe" {
        compiled.clear();
    } else if compiled.is_empty() {
        compiled.clone_from(&go_files);
    }
    Sources {
        go_files,
        compiled,
        errors,
    }
}

/// What a package imports: the entries of its import map, and every
/// other ID it imports under the ID itself, but for `C`. Under a path
/// that both have, the ID itself counts.
fn imports(json: Json<'_, '_>) -> Vec<(String, String)> {
    let mapped: HashSet<&str> = json.import_map().map(|(_, id)| id).collect();
    let unmapped = json.list(field::IMPORTS);
    let unmapped = unmapped.filter(|id| *id != "C" && !mapped.contains(id));
    let mut by_path: Vec<(&str, &str)> = json.import_map().collect();
    by_path.extend(unmapped.map(|id| (id, id)));
    // The sort keeps two of one path in their order, and the later
    // one stays.
    by_path.sort_by_key(|&(path, _)| path);
    by_path.dedup_by(|later, kept| {
        let same = later.0 == kept.0;
        if same {
            *kept = *later;
        }
        same
    });
    let owned = |(path, id): (&str, &str)| (path.to_owned(), id.to_owned());
    by_path.into_iter().map(owned).collect()
}

/// The file that `text`, a position or a message of an error, names
/// before its first colon, if there is such a file. A name that is
/// not absolute is in `dir`.
fn named_file(text: &str, dir: &str) -> Option<String> {
    let name = text.split(':').next().unwrap_or_default().trim();
    if name.is_empty() {
        return None;
    }
    let name = if gopath::is_abs(name) {
        name.to_owned()
    } else {
        gopath::join(dir, name)
    };
    fs::metadata(&name).is_ok().then_some(name)
}

/// Whether the error of a package without files may name a file of
/// the package: it has no import stack, or the package is the last on
/// it. A `go` command before 1.15 puts other packages there.
fn may_name_file(json: Json<'_, '_>, error: &Listed, id: &str, go: i64) -> bool {
    if json.list(field::GO_FILES).len() != 0 || json.list(field::COMPILED_GO_FILES).len() != 0 {
        return false;
    }
    let on_top = error.import_stack.last();
    on_top.is_none_or(|last| go >= 15 && last == id)
}

/// The error `error` of a package as go/packages words it: trimmed,
/// and an import cycle with the packages on the way.
fn problem(error: Listed) -> Problem {
    let mut msg = error.err.trim().to_owned();
    let cycle = matches!(
        &*msg,
        "import cycle not allowed" | "import cycle not allowed in test"
    );
    if cycle && !error.import_stack.is_empty() {
        let plain = |path: &String| path.strip_suffix(" (test)").unwrap_or(path).to_owned();
        let stack: Vec<String> = error.import_stack.iter().map(plain).collect();
        msg = format!("{msg}: import stack: [{}]", stack.join(" "));
    }
    Problem {
        pos: error.pos,
        msg,
    }
}

/// The package `json` under the ID `id`, with its error `error`.
fn node(
    json: Json<'_, '_>,
    id: &str,
    error: Option<Listed>,
    around: &Around<'_>,
) -> Result<Node, String> {
    let dir = json.text(field::DIR);
    let base = Base::new(dir);
    let deps_errors = json.deps_errors();
    let Sources {
        mut go_files,
        compiled: mut compiled_go_files,
        mut errors,
    } = sources(json, id, &base, &deps_errors);
    if !dir.is_empty() && !gopath::is_abs(dir) {
        return Err(format!(
            "internal error: go list returned non-absolute Package.Dir: {dir}"
        ));
    }
    if let Some(error) = error {
        if may_name_file(json, &error, id, around.go) {
            let named = |text: &str| named_file(text, around.dir);
            if let Some(file) = named(&error.pos).or_else(|| named(&error.err)) {
                compiled_go_files.push(file.clone());
                go_files.push(file);
            }
        }
        errors.push(problem(error));
    }
    let others = (field::C_FILES..=field::SYSO_FILES).filter(|&at| at != field::CGO_FILES);
    let ignored = [field::IGNORED_GO_FILES, field::IGNORED_OTHER_FILES];
    let package = Package {
        id: id.to_owned(),
        name: json.text(field::NAME).to_owned(),
        pkg_path: id.split(' ').next().unwrap_or_default().to_owned(),
        dir: dir.to_owned(),
        for_test: json.text(field::FOR_TEST).to_owned(),
        go_files,
        compiled_go_files,
        other_files: joined(&base, others.flat_map(|at| json.list(at))),
        embed_files: joined(&base, json.list(field::EMBED_FILES)),
        ignored_files: joined(&base, ignored.into_iter().flat_map(|at| json.list(at))),
        errors,
        deps_errors,
        module: json.module(),
    };
    let imports = imports(json);
    Ok(Node { package, imports })
}

/// The error of `old`, a package that is listed again, as an error
/// of the package that imports it, when it says that the import is
/// not allowed: where an older `go` command put such an error.
fn bubble(id: &str, old: &Listed) -> Result<Option<Bubbled>, String> {
    let said = |text: &str| old.err.contains(text);
    let kind = if said("not an importable package") {
        "not an importable package"
    } else if said("use of internal package") && said("not allowed") {
        "use of internal package not allowed"
    } else {
        return Ok(None);
    };
    let kind = quote(kind);
    let mut stack = old.import_stack.iter().rev();
    let Some(mut importer) = stack.next() else {
        return Err(format!(
            "internal error: go list gave a {kind} error with empty import stack"
        ));
    };
    if importer == id {
        // A command that put the package itself on top.
        importer = stack.next().ok_or_else(|| {
            format!(
                "internal error: go list gave a {kind} error \
                 with an import stack without importing package"
            )
        })?;
    }
    let problem = Problem {
        pos: old.pos.clone(),
        msg: old.err.clone(),
    };
    Ok(Some(Bubbled {
        importer: importer.clone(),
        problem,
    }))
}

impl Reading {
    /// Whether the package `json`, listed again under `id`, takes
    /// the place of the one read before: it does when that one had
    /// an error.
    fn replaces(
        &mut self,
        id: &str,
        json: Json<'_, '_>,
        erroneous: bool,
        out: &[u8],
    ) -> Result<bool, String> {
        let Some(old) = self.seen.get(id) else {
            return Ok(true);
        };
        let Some(error) = &old.error else {
            if erroneous {
                return Ok(false);
            }
            // Two packages without an error must be the same.
            let text = out.get(old.text.clone()).unwrap_or_default();
            let before = lsptypes::decode(json.0.kind(), text);
            if before.is_ok_and(|before| same::alike(before.root(), json.0)) {
                return Ok(false);
            }
            return Err(format!(
                "internal error: go list gives conflicting information for package {id}"
            ));
        };
        let bubbled = bubble(id, error)?;
        self.bubbled.extend(bubbled);
        Ok(true)
    }

    /// Takes the package `json`, whose text is at `text` in `out`.
    fn take(
        &mut self,
        json: Json<'_, '_>,
        text: Range<usize>,
        out: &[u8],
        around: &mut Around<'_>,
    ) -> Result<(), String> {
        let error = json.error();
        let mut id = json.text(field::IMPORT_PATH).to_owned();
        if id.is_empty() {
            return Err(error.map_or_else(
                || format!("package missing import path: {}", shown::pointer(json.0)),
                |Listed { pos, err, .. }| Problem { pos, msg: err }.text(),
            ));
        }
        // A directory without a package is listed by its path.
        if gopath::is_abs(&id)
            && error.is_some()
            && let Some(path) = (around.path_of)(&id)?
        {
            id = path;
        }
        if !self.replaces(&id, json, error.is_some(), out)? {
            return Ok(());
        }
        let node = node(json, &id, error.clone(), around)?;
        if !json.dep_only() {
            self.roots.push(id.clone());
        }
        let at = self.seen.get(&id).map_or(self.nodes.len(), |old| old.at);
        match self.nodes.get_mut(at) {
            Some(place) => *place = node,
            None => self.nodes.push(node),
        }
        self.seen.insert(id, Seen { at, text, error });
        Ok(())
    }

    /// The packages in the order of their IDs, each with the errors
    /// that came up from what it imports.
    fn finish(mut self) -> Response {
        for Bubbled { importer, problem } in self.bubbled {
            let place = self.seen.get(&importer);
            if let Some(node) = place.and_then(|seen| self.nodes.get_mut(seen.at)) {
                node.package.errors.push(problem);
            }
        }
        // A load that asks for the packages of a file asks for them in
        // this order.
        self.nodes.sort_by(|a, b| a.package.id.cmp(&b.package.id));
        Response {
            packages: self.nodes,
            roots: self.roots,
        }
    }
}

/// Reads `out`, what `go list -json` printed.
///
/// # Errors
///
/// The error of go/packages for text that is no JSON or does not fit
/// a package, for a package without an import path, and for packages
/// that contradict each other, and the error of `around.path_of`.
pub fn read(out: &[u8], around: &mut Around<'_>) -> Result<Response, String> {
    let kind = TypeId::named("Go.List").ok_or("rgopls: no type for a listed package")?;
    let mut stream = Stream::new(kind, out);
    let mut reading = Reading::default();
    while stream.more() {
        let from = stream.pos();
        let tree = stream
            .value()
            .map_err(|failure| format!("JSON decoding failed: {failure}"))?;
        reading.take(Json(tree.root()), from..stream.pos(), out, around)?;
    }
    Ok(reading.finish())
}
