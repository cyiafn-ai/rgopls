//! A workspace: the `go.work` file and the modules it names, read as the
//! `go` command reads them when it starts. Go's `LoadWorkFile` and the
//! half of `loadModFile` that is for a workspace.
//!
//! Whatever makes the `go` command stop is looked for first, in the
//! file and in every module, and only then what the loader does not
//! handle. The `go` command meets these in an order of its own, and a
//! caller that compares reasons can rely on a stop being named when
//! there is one.

use std::cmp::Ordering;
use std::collections::HashSet;

use gomodfile::{Entry, File, WorkFile as Parsed};
use gopath::{clean, is_abs, join};

use super::files::Files;
use super::godebug::{is_known_to, stops_over};
use super::gomod::{
    DEFAULT_GO, FIRST_STRICT_GO, Module, Requirements, above, ignores, roots as required, select,
    tools, unhandled, unplaced,
};
use super::modpath::check_import_path;
use super::needs::{NeedsGo, Step};
use super::paths::{in_dir, parent};
use super::replace::{Line, Replacements, Written, lines};
use super::request::{Request, WorkFile};
use super::requires::{direct_paths, drop_excluded, ignored_excluded, written_requires};
use super::tree::Tree;
use super::vendor::{self, Vendor};
use gover::{compare, is_toolchain};

/// The Go version of a `go.work` file that names none.
const DEFAULT_WORK_GO: &str = "1.18";

/// A workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    /// The directory of the `go.work` file.
    pub dir: Box<str>,
    /// The modules it names, in its order.
    pub modules: Vec<Module>,
    /// What the `replace` lines of the modules put in the place of
    /// modules.
    pub replacements: Replacements,
    /// What the vendor directory beside the file is to the `go`
    /// command.
    pub vendor: Vendor,
    /// What the `go` command warns of as it reads the modules.
    pub warnings: String,
    /// The paths that the modules require directly, see
    /// [`direct_paths`].
    pub direct: HashSet<Box<str>>,
}

/// The `go.work` file of a request, or `None` where the `go` command
/// works without one: Go's `FindGoWork`.
pub fn find_file<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<Option<String>> {
    match request.work {
        WorkFile::Off => Ok(None),
        WorkFile::At(file) => Ok(Some(file.into())),
        WorkFile::Auto => {
            // The `go` command does not look above GOROOT.
            let dir = above(tree, request.dir, "go.work", request.toolchain.goroot)?;
            Ok(dir.map(|dir| join(&dir, "go.work")))
        }
    }
}

/// A module that `go.work` names.
struct Member {
    /// The module.
    module: Module,
    /// Why the loader leaves a workspace with this module to the `go`
    /// command.
    left: Option<NeedsGo>,
    /// A directory that replaces a module and has no `go.mod` file
    /// that is read here.
    unread: Option<Box<str>>,
    /// Whether the module requires a module.
    requires: bool,
}

/// Reads the `go.mod` file of the module in `root`, which a `go.work`
/// file for the Go version `work_go` names. The `go` command stops over
/// a file it cannot take, and over one for a newer Go than `go.work`
/// is for. It passes over a `toolchain` line.
fn member<F: Files>(
    tree: &mut Tree<'_, F>,
    request: &Request<'_>,
    root: &str,
    work_go: &str,
) -> Step<Member> {
    let name = join(root, "go.mod");
    if !tree.is_file(&name)? {
        return Err(NeedsGo::WorkStops);
    }
    let data = tree.read(&name)?;
    let file = File::parse_main(&name, &data).or(Err(NeedsGo::WorkStops))?;
    let text = |text| str::from_utf8(file.syntax.text(text)).or(Err(NeedsGo::WorkStops));
    let written = file.go.map(|go| text(go.value)).transpose()?;
    let go = written.unwrap_or(DEFAULT_GO);
    let is_newer = |than: &str| compare(go, than) == Ordering::Greater;
    let is_strict = compare(go, FIRST_STRICT_GO) != Ordering::Less;
    if is_newer(request.toolchain.version) || (is_strict && is_newer(work_go)) {
        return Err(NeedsGo::WorkStops);
    }
    let path = text(file.module.ok_or(NeedsGo::WorkStops)?.value)?;
    if is_toolchain(path) || check_import_path(path).is_err() {
        return Err(NeedsGo::WorkStops);
    }
    let directive = unhandled(&file).map(NeedsGo::Directive);
    let tools = tools(&file).ok_or(NeedsGo::WorkStops)?;
    // Two directories in the place of one module stop the `go`
    // command. Any other line that is not done here is left to it.
    let of_file = Written {
        syntax: &file.syntax,
        replaces: &file.replaces,
        data: &data,
        root,
    };
    let (replaces, unread, undone) = match lines(tree, &of_file, request.toolchain.version) {
        Ok(lines) if lines.clash => return Err(NeedsGo::WorkStops),
        Ok(lines) => (lines.taken, lines.unread, None),
        Err(reason) => (Vec::new(), None, Some(reason)),
    };
    // A requirement that is not written as the `go` command writes it
    // is left to it, as for a module that is alone.
    let (required, odd) = match required(&file, &data) {
        Ok(required) => (required, None),
        Err(reason) => (Requirements::default(), Some(reason)),
    };
    let place = || {
        let within = |dir: &str, reason| in_dir(root, dir).map(|_| reason);
        let in_goroot = within(request.toolchain.goroot, NeedsGo::InGoroot);
        in_goroot.or_else(|| within(request.module_cache, NeedsGo::InModuleCache))
    };
    Ok(Member {
        module: Module {
            path: path.into(),
            root: root.into(),
            go_version: written.unwrap_or_default().into(),
            roots: required.roots,
            excludes: required.excludes,
            toolchain: None,
            replaces,
            tools,
            ignores: ignores(&file),
        },
        left: directive.or(undone).or(odd).or_else(place),
        unread,
        requires: !file.requires.is_empty(),
    })
}

/// The directories of the modules that the file `work` in `dir` names,
/// as the `go` command has them: a relative path joined to `dir`, an
/// absolute one as it is written. The `go` command stops over a
/// directory that is there twice. Here the module of that directory is
/// there twice, which stops the reading as well.
fn roots(work: &Parsed, dir: &str) -> Step<Vec<String>> {
    let root = |entry: &Entry| {
        let written = str::from_utf8(work.syntax.text(entry.value)).or(Err(NeedsGo::WorkStops))?;
        Ok(if is_abs(written) {
            written.into()
        } else {
            join(dir, written)
        })
    };
    work.uses.iter().map(root).collect()
}

/// What the `replace` lines of the `go.work` file `work`, whose bytes
/// are `data` and whose directory is `dir`, and the lines of the main
/// modules `modules` put in the place of modules, and the first
/// directory of a line of `go.work` without a `go.mod` file to read,
/// noted in `unread` where that has none. A line for every version of a main module is an error that the
/// `go` command stops over.
fn replacements<F: Files>(
    tree: &mut Tree<'_, F>,
    (work, data, dir): (&Parsed, &[u8], &str),
    local: &str,
    modules: &[Module],
    unread: &mut Option<Box<str>>,
) -> Step<Replacements> {
    let written = Written {
        syntax: &work.syntax,
        replaces: &work.replaces,
        data,
        root: dir,
    };
    let lines = match lines(tree, &written, local) {
        Err(NeedsGo::Directive(verb)) => return Err(NeedsGo::WorkDirective(verb)),
        found => found?,
    };
    let is_main = |line: &Line| {
        line.old.version.is_empty() && modules.iter().any(|module| module.path == line.old.path)
    };
    if lines.clash || lines.taken.iter().any(is_main) {
        return Err(NeedsGo::WorkStops);
    }
    // A `replace` line of `go.work` comes first: it settles what the
    // lines of two modules say of its module, however they differ.
    // Lines of two modules that the `go` command cannot take together
    // stop it as well.
    *unread = unread.take().or(lines.unread);
    Replacements::new(modules, Some(dir), &lines.taken)
}

/// The go line of `work` for a toolchain of the version `local`, which
/// stops over a newer one and over a `godebug` line it does not know.
fn go_line<'w>(work: &'w Parsed, local: &str) -> Step<Option<&'w str>> {
    let go = work.go.map(|go| str::from_utf8(work.syntax.text(go.value)));
    let go = go.transpose().or(Err(NeedsGo::WorkStops))?;
    if go.is_some_and(|go| compare(go, local) == Ordering::Greater) {
        return Err(NeedsGo::WorkStops);
    }
    let settings = work.godebugs.iter();
    let settings = settings.map(|line| (work.syntax.text(line.key), work.syntax.text(line.value)));
    if is_known_to(local) && stops_over(settings, local) {
        return Err(NeedsGo::WorkStops);
    }
    Ok(go)
}

/// Reads the `go.work` file `file` and the `go.mod` file of every
/// module it names.
pub fn read<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>, file: &str) -> Step<Work> {
    if !tree.is_file(file)? {
        return Err(NeedsGo::WorkStops);
    }
    let data = tree.read(file)?;
    select(&data, &request.toolchain)?;
    let work = Parsed::parse(file, &data).or(Err(NeedsGo::WorkStops))?;
    let local = request.toolchain.version;
    let go = go_line(&work, local)?;
    let dir = parent(file);
    let roots = roots(&work, dir)?;
    let mut modules: Vec<Module> = Vec::with_capacity(roots.len());
    let mut left = None;
    let mut unread = None;
    let mut requires = false;
    for root in &roots {
        let member = member(tree, request, &clean(root), go.unwrap_or(DEFAULT_WORK_GO))?;
        if modules
            .iter()
            .any(|module| module.path == member.module.path)
        {
            return Err(NeedsGo::WorkStops);
        }
        left = left.or(member.left);
        unread = unread.or(member.unread);
        requires |= member.requires;
        modules.push(member.module);
    }
    let written = written_requires(&modules);
    let ignored = ignored_excluded(&modules);
    let direct = direct_paths(&modules);
    drop_excluded(&mut modules);
    // A directory that is not written as a clean path gives the `go`
    // command two names for one module.
    if roots.iter().any(|root| clean(root) != *root) {
        return Err(NeedsGo::WorkDirective("use"));
    }
    if !work.godebugs.is_empty() && !is_known_to(local) {
        return Err(NeedsGo::WorkDirective("godebug"));
    }
    // Without modules the `go` command makes up one for the command
    // line, and reads neither the `replace` lines of `go.work` nor the
    // vendor directory.
    if modules.is_empty() {
        return Err(NeedsGo::WorkWithoutModules);
    }
    let replacements = replacements(tree, (&work, &data, dir), local, &modules, &mut unread)?;
    let vendor = vendor::find(tree, dir, go, false, local)?;
    let vendor = vendor.settled(&modules, &written, &replacements)?;
    // A replacement without a `go.mod` file to read counts where the
    // workspace has a graph of required modules.
    let unread = unread.filter(|_| requires).map(NeedsGo::Replacement);
    left.or(unread)
        .or_else(|| unplaced(&modules, &replacements))
        .map_or(Ok(()), Err)?;
    let warnings = if vendor.used().is_some() {
        ignored
    } else {
        String::new()
    };
    Ok(Work {
        dir: dir.into(),
        modules,
        replacements,
        vendor,
        warnings,
        direct,
    })
}
