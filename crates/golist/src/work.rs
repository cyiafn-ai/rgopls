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

use gomodfile::{Entry, File, WorkFile as Parsed};
use gopath::{clean, is_abs, join};

use super::files::Files;
use super::godebug::{is_known_to, stops_over};
use super::gomod::{
    DEFAULT_GO, FIRST_STRICT_GO, Module, above, roots as required, unhandled, vendor_unused,
};
use super::modpath::check_import_path;
use super::needs::{NeedsGo, Step};
use super::paths::{in_dir, parent};
use super::request::{Request, WorkFile};
use super::tree::Tree;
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
    /// Why the `go` command does not build from the vendor directory
    /// beside the file, in Go's words, or `None` without one.
    pub vendor_unused: Option<Box<str>>,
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
    let file = File::parse(&name, &data).or(Err(NeedsGo::WorkStops))?;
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
    // A requirement that is not written as the `go` command writes it
    // is left to it, as for a module that is alone.
    let (roots, odd) = match required(&file, &data) {
        Ok(roots) => (roots, None),
        Err(reason) => (Vec::new(), Some(reason)),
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
            roots,
            toolchain: None,
        },
        left: directive.or(odd).or_else(place),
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

/// The verb of the first directive of `work` that the loader does not
/// handle. A directory that is not written as a clean path counts: the
/// `go` command then has two names for one module.
fn undone(work: &Parsed, roots: &[String]) -> Option<&'static str> {
    [
        ("replace", work.replaces.is_empty()),
        ("toolchain", work.toolchain.is_none()),
        ("use", roots.iter().all(|root| clean(root) == *root)),
    ]
    .into_iter()
    .find_map(|(verb, is_fine)| (!is_fine).then_some(verb))
}

/// Reads the `go.work` file `file` and the `go.mod` file of every
/// module it names.
pub fn read<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>, file: &str) -> Step<Work> {
    if !tree.is_file(file)? {
        return Err(NeedsGo::WorkStops);
    }
    let work = Parsed::parse(file, &tree.read(file)?).or(Err(NeedsGo::WorkStops))?;
    let go = work.go.map(|go| str::from_utf8(work.syntax.text(go.value)));
    let go = go.transpose().or(Err(NeedsGo::WorkStops))?;
    let local = request.toolchain.version;
    if go.is_some_and(|go| compare(go, local) == Ordering::Greater) {
        return Err(NeedsGo::WorkStops);
    }
    let settings = work.godebugs.iter();
    let settings = settings.map(|line| (work.syntax.text(line.key), work.syntax.text(line.value)));
    if is_known_to(local) && stops_over(settings, local) {
        return Err(NeedsGo::WorkStops);
    }
    let dir = parent(file);
    let roots = roots(&work, dir)?;
    let mut modules: Vec<Module> = Vec::with_capacity(roots.len());
    let mut left = None;
    for root in &roots {
        let member = member(tree, request, &clean(root), go.unwrap_or(DEFAULT_WORK_GO))?;
        if modules
            .iter()
            .any(|module| module.path == member.module.path)
        {
            return Err(NeedsGo::WorkStops);
        }
        left = left.or(member.left);
        modules.push(member.module);
    }
    if let Some(verb) = undone(&work, &roots) {
        return Err(NeedsGo::WorkDirective(verb));
    }
    if !work.godebugs.is_empty() && !is_known_to(local) {
        return Err(NeedsGo::WorkDirective("godebug"));
    }
    let vendor_unused = vendor_unused(tree, dir, "go.work", go)?;
    if modules.is_empty() {
        return Err(NeedsGo::WorkWithoutModules);
    }
    left.map_or(Ok(()), Err)?;
    Ok(Work {
        dir: dir.into(),
        modules,
        vendor_unused,
    })
}
