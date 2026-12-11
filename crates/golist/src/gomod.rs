//! A main module: what its `go.mod` file says, read as the `go` command
//! reads the one above the working directory.

use std::cmp::Ordering;
use std::iter::once;

use gomodfile::{Exclude, File, LineId, ModVersion};
use gopath::join;

use super::files::Files;
use super::godebug::{is_known_to, stops_over};
use super::ignore::Ignores;
use super::modcache::{Release, has_place, is_full};
use super::modpath::check_import_path;
use super::needs::{NeedsGo, Step};
use super::paths::{parent, relative};
use super::replace::{Line, Replacements, lines};
use super::request::{Request, Toolchain};
use super::tree::Tree;
use super::vendor::{self, Vendor};
use gover::{compare, from_toolchain, is_toolchain, lookup, mod_compare};

/// The first Go that knows toolchain lines: Go's `GoStrictVersion`.
pub const FIRST_STRICT_GO: &str = "1.21";

/// The Go version of a module that names none.
pub const DEFAULT_GO: &str = "1.16";

/// The first Go whose modules name every module they build with, so
/// that the `go.mod` files below those they name need not be read: Go's
/// `ExplicitIndirectVersion`.
pub const FIRST_PRUNED_GO: &str = "1.17";

/// A module that the main module requires: a line of its `go.mod` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    /// The module and its version.
    pub release: Release,
    /// Whether the line says `// indirect`: no package of the main
    /// module imports from the module.
    pub indirect: bool,
    /// The place of its line among the `require` lines of the file,
    /// from 0. The `go` command keeps that order for a module of a
    /// workspace.
    pub place: usize,
}

/// A main module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// Its path.
    pub path: Box<str>,
    /// Its directory.
    pub root: Box<str>,
    /// The version of its `go` directive, as `go list` prints it. A
    /// module of a `go.work` file that has no such directive has none.
    pub go_version: Box<str>,
    /// The modules it requires, in Go's order: by path, and the
    /// versions of one path from low to high. A requirement that an
    /// `exclude` line of a main module names is not among them.
    pub roots: Vec<Root>,
    /// The versions that its `exclude` lines name. No `go.mod` file of
    /// the build requires one of them.
    pub excludes: Vec<Release>,
    /// The toolchain that its `toolchain` directive names.
    pub toolchain: Option<Box<str>>,
    /// Its `replace` lines, each for a module or a version of one
    /// that no line before it is for.
    pub replaces: Vec<Line>,
    /// The packages of its `tool` lines. The pattern `all` names them
    /// with the packages of the module.
    pub tools: Vec<Box<str>>,
    /// Its `ignore` lines.
    pub ignores: Ignores,
}

impl Module {
    /// What the module requires of Go itself, as the modules that the
    /// `go` command has stand for it: `go` at the version of the go
    /// line, and `toolchain` where a line names one.
    #[must_use]
    pub fn go_roots(&self) -> Vec<Release> {
        let go = Release::new("go", &self.go_version);
        let toolchain = self.toolchain.iter();
        let toolchain = toolchain.map(|name| Release::new("toolchain", name));
        once(go).chain(toolchain).collect()
    }

    /// Whether a `require` line names the module itself or a module
    /// that the line before it names too: Go's `hasRedundantRoot`.
    /// The `go` command then looks at once whether the file needs a
    /// change, where it else looks after the packages are found.
    pub(crate) fn has_redundant_root(&self) -> bool {
        let releases = || self.roots.iter().map(|root| &root.release);
        let mut pairs = releases().zip(releases().skip(1));
        releases().any(|release| release.path == self.path)
            || pairs.any(|(one, next)| one.path == next.path)
    }

    /// Whether the `go` command, which writes one line for a module
    /// that `require` lines name twice, drops a `// indirect` comment
    /// that the last of those lines has: the module is direct where
    /// any line for it is. Only where it builds from the vendor
    /// directory is that a change it stops over.
    pub(crate) fn drops_indirect(&self) -> bool {
        let is_direct = |path: &str| {
            self.roots
                .iter()
                .any(|root| *root.release.path == *path && !root.indirect)
        };
        let is_last = |line: &Root| {
            let same = self
                .roots
                .iter()
                .filter(|root| root.release == line.release);
            same.map(|root| root.place).max() == Some(line.place)
        };
        self.has_redundant_root()
            && self
                .roots
                .iter()
                .any(|root| root.indirect && is_last(root) && is_direct(&root.release.path))
    }

    /// Whether the module is written for a Go whose modules name every
    /// module they build with: Go's pruning. Below a module for an
    /// older Go the `go` command reads every `go.mod` file.
    pub(crate) fn is_pruned(&self) -> bool {
        compare(&self.go_version, FIRST_PRUNED_GO) != Ordering::Less
    }

    /// The path of its `go.mod` file.
    #[must_use]
    pub fn go_mod(&self) -> String {
        join(&self.root, "go.mod")
    }
}

/// The main module of a listing without a `go.work` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alone {
    /// The module.
    pub module: Module,
    /// What the vendor directory beside `go.mod` is to the `go`
    /// command.
    pub vendor: Vendor,
    /// Whether the `go` command takes out the `toolchain` line, which
    /// it wants written when the packages are loaded.
    pub drops_toolchain: bool,
}

/// The nearest directory at or above `dir` that has the file `name`,
/// looking no further up than below `stop`.
pub fn above<F: Files>(
    tree: &mut Tree<'_, F>,
    dir: &str,
    name: &str,
    stop: &str,
) -> Step<Option<Box<str>>> {
    let mut at = dir;
    loop {
        if tree.is_file(&join(at, name))? {
            return Ok(Some(at.into()));
        }
        let up = parent(at);
        if up == at || up == stop {
            return Ok(None);
        }
        at = up;
    }
}

/// The verb of the first directive that the loader does not handle.
/// A `replace` line has rules of its own, see `replace.rs`.
pub fn unhandled(file: &File) -> Option<&'static str> {
    file.asks_about_retract().then_some("retract")
}

/// The packages of the `tool` lines of `file`, or `None` where a line
/// names what is no import path: Go's `module.CheckImportPath`, over
/// which the `go` command stops.
pub fn tools(file: &File) -> Option<Vec<Box<str>>> {
    let paths = file.tools.iter().map(|line| {
        let path = str::from_utf8(file.syntax.text(line.value)).ok()?;
        check_import_path(path).is_ok().then(|| path.into())
    });
    paths.collect()
}

/// The `ignore` lines of `file`.
pub fn ignores(file: &File) -> Ignores {
    Ignores::new(file.ignores.iter().map(|line| file.syntax.text(line.value)))
}

/// A text of a `go.mod` file as a string.
pub fn text(file: &File, text: gomodfile::Text) -> Step<&str> {
    str::from_utf8(file.syntax.text(text)).or(Err(NeedsGo::ModulePath))
}

/// Whether the line `written` of a `go.mod` file spells `version` in
/// full. The parser reads `v1.2` as `v1.2.0`, where the `go` command
/// asks a server for the newest `v1.2`.
pub fn is_spelled(written: &[u8], version: &str) -> bool {
    let is_edge = |byte: Option<&u8>| {
        byte.is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'"' | b'`'))
    };
    let starts = 0..written.len();
    starts.into_iter().any(|start| {
        let (before, rest) = written.split_at(start);
        rest.strip_prefix(version.as_bytes()).is_some_and(|after| {
            is_edge(before.last()) && (is_edge(after.first()) || after.starts_with(b"//"))
        })
    })
}

/// What the `require` and `exclude` lines of the `go.mod` file of a
/// main module say.
#[derive(Debug, Default)]
pub struct Requirements {
    /// See [`Module::roots`].
    pub roots: Vec<Root>,
    /// See [`Module::excludes`].
    pub excludes: Vec<Release>,
}

/// The module and version of a `require` or `exclude` line of `file`,
/// whose bytes are `data`, or `None` for a version that the `go`
/// command does not take as it is written: it asks a server about one
/// that is not in full, and reads one of `gopkg.in` in a form from
/// before modules another way.
fn as_written(file: &File, data: &[u8], line: LineId, module: ModVersion) -> Step<Option<Release>> {
    let path = text(file, module.path)?;
    let version = text(file, module.version)?;
    let line = file.syntax.line(line);
    let written = line.and_then(|line| data.get(line.start.byte()..line.end.byte()));
    let is_old_form = path.starts_with("gopkg.in/") && version.contains("-gopkgin-");
    let is_taken = written.is_some_and(|written| is_spelled(written, version)) && is_full(version);
    Ok((is_taken && !is_old_form).then(|| Release::new(path, version)))
}

/// The modules that `file`, whose bytes are `data`, requires: Go's
/// `rootsFromModFile`, sorted as Go's `gover.ModSort` sorts them, and
/// the versions that it excludes. A requirement or an exclusion whose
/// version the `go` command would first ask a server about is left to
/// it. So is a requirement whose module path no server can have,
/// unless a directory replaces the module: [`unplaced`] finds that
/// once the `replace` lines of all main modules are known.
pub fn roots(file: &File, data: &[u8]) -> Step<Requirements> {
    let exclude = |exclude: &Exclude| {
        as_written(file, data, exclude.syntax, exclude.module)?.ok_or(NeedsGo::Directive("exclude"))
    };
    let excludes = file
        .excludes
        .iter()
        .map(exclude)
        .collect::<Step<Vec<Release>>>()?;
    let mut roots = Vec::with_capacity(file.requires.len());
    for (place, require) in file.requires.iter().enumerate() {
        let Some(release) = as_written(file, data, require.syntax, require.module)? else {
            let path = text(file, require.module.path)?;
            return Err(NeedsGo::Requirement(path.into()));
        };
        roots.push(Root {
            release,
            indirect: require.indirect,
            place,
        });
    }
    roots.sort_by(|one, other| {
        let (one, other) = (&one.release, &other.release);
        let by_path = one.path.cmp(&other.path);
        by_path.then_with(|| mod_compare(&one.path, &one.version, &other.version))
    });
    Ok(Requirements { roots, excludes })
}

/// Every module and version that a `require` line of `modules` names,
/// excluded or not, as the `go` command checks them against
/// `vendor/modules.txt`.
pub fn written_requires(modules: &[Module]) -> Vec<Release> {
    let roots = modules.iter().flat_map(|module| &module.roots);
    roots.map(|root| root.release.clone()).collect()
}

/// Takes away the requirements that an `exclude` line of any of
/// `modules` names, and says whether there was one. The `go` command
/// passes over such a requirement in every `go.mod` file that it reads,
/// and the files of the main modules are among them.
pub fn drop_excluded(modules: &mut [Module]) -> bool {
    let excluded = modules.iter().flat_map(|module| &module.excludes);
    let excluded: Vec<Release> = excluded.cloned().collect();
    let mut is_dropped = false;
    for module in modules {
        let before = module.roots.len();
        module
            .roots
            .retain(|root| !excluded.contains(&root.release));
        is_dropped |= module.roots.len() < before;
    }
    is_dropped
}

/// Why the main modules `modules` are left to the `go` command over a
/// requirement: the first one whose module the module cache has no
/// place for and no line of `replacements` puts a directory in the
/// place of. The `go` command would ask a server for it, and none has
/// such a path.
pub fn unplaced(modules: &[Module], replacements: &Replacements) -> Option<NeedsGo> {
    let mut roots = modules.iter().flat_map(|module| &module.roots);
    let odd =
        roots.find(|root| !has_place(&root.release) && replacements.of(&root.release).is_none());
    odd.map(|root| NeedsGo::Requirement(root.release.path.clone()))
}

/// Whether the `go` command keeps the toolchain line `toolchain` of a
/// `go.mod` file whose go line says `go_version`. It takes out a line
/// that says what the go line says, or names a Go from before there
/// were such lines, and it stops when the packages are loaded. A line
/// for an older Go than the go line stays until the graph is read,
/// which asks for the toolchain of the go line.
fn is_kept(toolchain: &str, go_version: &str) -> bool {
    toolchain.strip_prefix("go") != Some(go_version)
        && compare(from_toolchain(toolchain), FIRST_STRICT_GO) != Ordering::Less
}

/// Parses the `go.mod` file `name`, whose bytes are `data`. Its errors
/// name the file as the `go` command does, as seen from where it runs.
/// The `go` command reads a file with errors once more as it reads
/// the file of a dependency, and where that reading is sound and for
/// a Go newer than the toolchain, it says so in place of the errors:
/// Go's `ReadModFile`.
fn parse(request: &Request<'_>, name: &str, data: &[u8]) -> Step<File> {
    let short = relative(request.dir, name);
    let shown = if short.len() < name.len() {
        &short
    } else {
        name
    };
    File::parse_main(shown, data).map_err(|errors| {
        let local = request.toolchain.version;
        let is_newer = |file: &File| {
            let version = file.go.map(|go| text(file, go.value));
            version.is_some_and(|version| version.is_ok_and(|version| is_after(version, local)))
        };
        match File::parse_main_lax(shown, data) {
            Ok(lax) if is_newer(&lax) => NeedsGo::NewerGo,
            Ok(_) | Err(_) => NeedsGo::GoMod(errors.to_string().into()),
        }
    })
}

/// Whether the Go version `version` is newer than `local`.
fn is_after(version: &str, local: &str) -> bool {
    compare(version, local) == Ordering::Greater
}

/// The version of the `go` line of `file`, or the one that a file
/// without the line is for, and the name of its `toolchain` line, or
/// nothing. A file for a Go newer than `local`, the one of the
/// toolchain, is left to the `go` command.
fn versions<'f>(file: &'f File, local: &str) -> Step<(&'f str, &'f str)> {
    let go_version = file.go.map_or(Ok(DEFAULT_GO), |go| text(file, go.value))?;
    if is_after(go_version, local) {
        return Err(NeedsGo::NewerGo);
    }
    let toolchain = file
        .toolchain
        .map_or(Ok(""), |entry| text(file, entry.value))?;
    Ok((go_version, toolchain))
}

/// Go's `toolchain.Select`, which runs before the `go` command reads
/// anything else: where `toolchain` lets it switch, it runs the newer
/// Go that the go line or the toolchain line of `data`, the `go.work`
/// or `go.mod` file it works with, asks for, and it stops over a
/// toolchain line that names no Go. It reads the lines without
/// parsing the file. Both are left to the `go` command.
pub fn select(data: &[u8], toolchain: &Toolchain<'_>) -> Step<()> {
    if !toolchain.switches {
        return Ok(());
    }
    let named = lookup(data, "toolchain");
    if !named.is_empty() && named != "default" {
        let version = from_toolchain(&named);
        if version.is_empty() {
            return Err(NeedsGo::Directive("toolchain"));
        }
        if is_after(version, toolchain.version) {
            return Err(NeedsGo::NewerGo);
        }
    }
    if is_after(&lookup(data, "go"), toolchain.version) {
        return Err(NeedsGo::NewerGo);
    }
    Ok(())
}

/// Reads the `go.mod` file of the module in `root`, the main module of
/// a listing without a `go.work` file.
pub fn read<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>, root: &str) -> Step<Alone> {
    let name = join(root, "go.mod");
    let data = tree.read(&name)?;
    select(&data, &request.toolchain)?;
    let file = parse(request, &name, &data)?;
    if let Some(verb) = unhandled(&file) {
        return Err(NeedsGo::Directive(verb));
    }
    let local = request.toolchain.version;
    if !file.godebugs.is_empty() && !is_known_to(local) {
        return Err(NeedsGo::Directive("godebug"));
    }
    let (go_version, toolchain) = versions(&file, local)?;
    let written = file.go.is_some().then_some(go_version);
    let vendor = vendor::find(tree, root, written, true, local)?;
    let module = file.module.ok_or(NeedsGo::ModulePath)?;
    let path = text(&file, module.value)?;
    if is_toolchain(path) {
        return Err(NeedsGo::ModulePath);
    }
    let replaces = lines(tree, &file, &data, root, local)?;
    if let Some(dir) = replaces.unread.filter(|_| !file.requires.is_empty()) {
        return Err(NeedsGo::Replacement(dir));
    }
    let required = roots(&file, &data)?;
    let settings = file.godebugs.iter();
    let settings = settings.map(|line| (file.syntax.text(line.key), file.syntax.text(line.value)));
    // The `go` command stops over a wrong `godebug` line and over two
    // directories for one module before it checks the module path. A
    // `godebug` line that is fine changes nothing of a listing.
    let stops_first = replaces.clash || stops_over(settings, local);
    if stops_first {
        return Err(NeedsGo::Stops);
    }
    if !stops_first && check_import_path(path).is_err() {
        return Err(NeedsGo::ModulePath);
    }
    let tools = tools(&file).ok_or(NeedsGo::Stops)?;
    let module = Module {
        path: path.into(),
        root: root.into(),
        go_version: go_version.into(),
        roots: required.roots,
        excludes: required.excludes,
        toolchain: file.toolchain.is_some().then(|| toolchain.into()),
        replaces: replaces.taken,
        tools,
        ignores: ignores(&file),
    };
    Ok(Alone {
        vendor,
        module,
        drops_toolchain: file.toolchain.is_some() && !is_kept(toolchain, go_version),
    })
}

#[cfg(test)]
mod tests {
    use super::is_spelled;

    #[test]
    fn a_version_is_spelled_when_the_line_has_it_whole() {
        for (line, version, wanted) in [
            ("require example.com/x v1.2.0", "v1.2.0", true),
            ("\texample.com/x v1.2.0 // indirect", "v1.2.0", true),
            ("\texample.com/x v1.2.0// indirect", "v1.2.0", true),
            ("\texample.com/x\tv1.2.0\t", "v1.2.0", true),
            ("require example.com/x \"v1.2.0\"", "v1.2.0", true),
            ("require example.com/x `v1.2.0`", "v1.2.0", true),
            ("require example.com/x v1.2", "v1.2.0", false),
            ("require example.com/x v1.2.0.1", "v1.2.0", false),
            ("require example.com/x v1.2.0/", "v1.2.0", false),
            ("require example.com/xv1.2.0", "v1.2.0", false),
            ("require example.com/x v1.2 // v1.2.0x", "v1.2.0", false),
            ("require example.com/v1.2.0/x v1.2", "v1.2.0", false),
            ("", "v1.2.0", false),
        ] {
            assert_eq!(is_spelled(line.as_bytes(), version), wanted, "{line}");
        }
    }
}
