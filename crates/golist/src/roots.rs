//! From the patterns of a request to the packages they name: the
//! matching half of Go's `modload.LoadPackages`.

use gobuild::{Fault, Flavour, List};
use gopath::{clean, join};

use super::files::{Files, Kind};
use super::gomod::{Module, above};
use super::modcache::Release;
use super::modules::{graph, whole_dir};
use super::needs::{NeedsGo, Step};
use super::paths::{base, in_dir, parent};
use super::pattern::{Matcher, Pattern};
use super::replace::Target;
use super::session::Session;
use gover::is_toolchain;

/// Why a pattern, or a directory it names, gives no package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchFault {
    /// The directory has no Go files. It holds the directory.
    NoGo(Box<str>),
    /// Any other error, in Go's words.
    Other(Box<str>),
}

/// What a pattern matches.
#[derive(Clone, Debug)]
pub struct Matched {
    /// The pattern.
    pub pattern: Pattern,
    /// The import paths of the packages, in Go's order.
    pub packages: Vec<Box<str>>,
    /// The first error of matching the pattern.
    pub fault: Option<MatchFault>,
}

impl Matched {
    /// What `pattern` matches before anything is looked for.
    pub(crate) const fn of(pattern: Pattern) -> Self {
        Self {
            pattern,
            packages: Vec::new(),
            fault: None,
        }
    }

    /// Keeps `fault` if it is the first.
    fn fail(&mut self, fault: MatchFault) {
        self.fault.get_or_insert(fault);
    }

    /// Keeps the error text `text` if it is the first.
    fn fail_with(&mut self, text: String) {
        self.fail(MatchFault::Other(text.into()));
    }
}

/// What resolving a directory to a package gives.
enum Resolved {
    /// The import path.
    Package(String),
    /// A directory that a wildcard passes over without an error.
    Passed(&'static str),
    /// An error.
    Fault(MatchFault),
}

/// The import path of the package in the directory `dir`, where that
/// is a directory of a module of the module cache that the build takes
/// packages from: Go's `pathInModuleCache`. The modules that a main
/// module which is alone requires are asked first. For any other
/// directory the graph is read, and stays read.
fn path_in_cache<F: Files>(session: &mut Session<'_, F>, dir: &str) -> Step<Option<String>> {
    let holds = |session: &mut Session<'_, F>, release: &Release| -> Step<Option<String>> {
        if is_toolchain(&release.path) {
            return Ok(None);
        }
        let root = match session.mains.replacements.of(release) {
            Some(Target::Dir { dir, .. }) => Some(dir.to_string()),
            Some(Target::Module(actual)) => whole_dir(session, &actual.clone())?,
            None => whole_dir(session, release)?,
        };
        let below = root.as_deref().and_then(|root| in_dir(dir, root));
        let is_package = |below: &&str| {
            !below.contains("/vendor/") && !below.starts_with("vendor/") && !below.contains('@')
        };
        Ok(below
            .filter(is_package)
            .map(|below| join(&release.path, below)))
    };
    // A workspace has no such modules: its graph is asked at once.
    // Nor is a line that requires the main module itself one of them:
    // the build takes the main module as it is.
    let single = session.mains.single().into_iter();
    let roots = single.flat_map(|module| {
        let others = module
            .roots
            .iter()
            .filter(|root| root.release.path != module.path);
        others.map(|root| root.release.clone())
    });
    let roots: Vec<Release> = roots.collect();
    // Go passes over a root that the file requires at a higher version
    // as well. Such a file stops it in any case.
    for root in &roots {
        if let Some(path) = holds(session, root)? {
            return Ok(Some(path));
        }
    }
    // In vendor mode the graph is the modules of the vendor directory.
    let listed: Vec<Release> = match session.mains.vendor.used() {
        Some(vendored) => vendored.build_list(),
        None => graph(session)?.build_list(),
    };
    for release in &listed {
        if let Some(path) = holds(session, release)? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// Go's `resolveLocalPackage`: the import path of the package in the
/// directory `dir`.
fn resolve_local<F: Files>(session: &mut Session<'_, F>, dir: &str) -> Step<Resolved> {
    let abs = session.request.absolute(dir);
    match session.import(&abs, Some(Flavour::Build))? {
        None if !session.exists(&abs)? => {
            let reason = if session.tree.is_under_file(&abs)? {
                "not a directory"
            } else {
                "directory not found"
            };
            return Ok(Resolved::Fault(MatchFault::Other(
                format!("stat {abs}: {reason}").into(),
            )));
        }
        Some(package)
            if matches!(package.fault, Some(Fault::NoGo(_)))
                && package.listed(List::IgnoredGo).next().is_none() =>
        {
            return Ok(Resolved::Fault(MatchFault::NoGo(abs.into())));
        }
        None | Some(_) => {}
    }
    if let Some(resolved) = resolve_in_mains(session, &abs)? {
        return Ok(resolved);
    }
    Ok(match in_dir(&abs, &session.goroot_src) {
        Some("builtin") => {
            Resolved::Passed("\"builtin\" is a pseudo-package, not an importable package")
        }
        Some(rest) if rest != "." && !rest.contains('@') => Resolved::Package(rest.into()),
        Some(_) | None => {
            if let Some(path) = path_in_cache(session, &abs)? {
                return Ok(Resolved::Package(path));
            }
            Resolved::Fault(MatchFault::Other(outside(session, &abs)?.into()))
        }
    })
}

/// Go's error for the directory `abs`, which is in no module of the
/// build.
fn outside<F: Files>(session: &mut Session<'_, F>, abs: &str) -> Step<String> {
    let short = session.short_path(abs)?;
    let named = if short == "." {
        "current directory".into()
    } else {
        format!("directory {short}")
    };
    if !session.mains.is_workspace() {
        return Ok(format!("{named} outside {}", session.mains.scope()));
    }
    Ok(match above(&mut session.tree, abs, "go.mod", "")? {
        Some(root) => format!(
            "{named} is contained in a module that is not one of the workspace modules \
             listed in go.work. You can add the module to the workspace using:\n\tgo work use {}",
            session.short_path(&root)?
        ),
        None => format!("{named} outside {}", session.mains.scope()),
    })
}

/// The import path of the directory `abs` where a main module has it,
/// or `None` where none could. The module whose directory it is comes
/// first. Then the modules are asked in their order, and where none has
/// the package the error names the one with the longest path.
fn resolve_in_mains<F: Files>(session: &mut Session<'_, F>, abs: &str) -> Step<Option<Resolved>> {
    let mains = &session.mains.modules;
    if let Some(module) = mains.iter().find(|module| *module.root == *abs) {
        return Ok(Some(Resolved::Package(module.path.to_string())));
    }
    let mains = mains.len();
    let (mut longest, mut lacking) = (0, None);
    for place in 0..mains {
        let Some(module) = session.mains.modules.get(place) else {
            continue;
        };
        let Some(suffix) = in_dir(abs, &module.root).filter(|rest| !rest.contains('@')) else {
            continue;
        };
        if let Some(package) = suffix.strip_prefix("vendor/") {
            let text = match session.mains.vendor.used() {
                None => format!("without -mod=vendor, directory {abs} has no package path"),
                Some(vendored) if vendored.lists(package) => {
                    return Ok(Some(Resolved::Package(package.into())));
                }
                Some(_) => format!("directory {abs} is not a package listed in vendor/modules.txt"),
            };
            return Ok(Some(Resolved::Fault(MatchFault::Other(text.into()))));
        }
        let module = module.path.clone();
        let package = format!("{module}/{suffix}");
        let held = session.dir_in_main(place, &package)?;
        if held.is_some_and(|held| held.has_go) {
            return Ok(Some(Resolved::Package(package)));
        }
        if module.len() > longest {
            longest = module.len();
            let text = format!("main module ({module}) does not contain package {package}");
            lacking = Some(Resolved::Fault(MatchFault::Other(text.into())));
        }
    }
    Ok(lacking)
}

/// Go's `matchLocalDirs` and `MatchDirs`: the directories that a
/// pattern with a wildcard names, as Go writes them.
fn match_dirs<F: Files>(session: &mut Session<'_, F>, matched: &mut Matched) -> Step<Vec<String>> {
    let pattern = matched.pattern.text.clone();
    let wild = pattern.find("...").unwrap_or(pattern.len());
    let head = pattern.get(..wild.saturating_add(3)).unwrap_or(&pattern);
    let prefix_dir = session.request.absolute(parent(&clean(head)));
    let nearest = above(&mut session.tree, &prefix_dir, "go.mod", "")?;
    let is_ours = nearest.is_some_and(|root| session.mains.of_root(&root).is_some());
    let is_cached = |session: &mut Session<'_, F>| -> Step<bool> {
        Ok(path_in_cache(session, &prefix_dir)?.is_some())
    };
    if !is_ours && in_dir(&prefix_dir, &session.goroot_src).is_none() && !is_cached(session)? {
        let short = session.short_path(&prefix_dir)?;
        let scope = session.mains.scope();
        matched.fail_with(format!("directory prefix {short} does not contain {scope}"));
        return Ok(Vec::new());
    }
    let begin = Begin::of(&pattern);
    let top_abs = session.request.absolute(&begin.top);
    let roots = session.mains.modules.iter().map(|module| &*module.root);
    if !roots.clone().any(|root| in_dir(&top_abs, root).is_some()) {
        let plural = if session.mains.modules.len() > 1 {
            "s"
        } else {
            ""
        };
        let roots: Vec<&str> = roots.collect();
        matched.fail_with(format!(
            "directory {top_abs} is outside module root{plural} ({})",
            roots.join(", ")
        ));
    }
    // Go takes the `ignore` lines of the last module that the
    // directory is in, which is not the nearest one where the modules
    // of a workspace are inside each other.
    let modules = &session.mains.modules;
    let home = modules
        .iter()
        .rposition(|module| in_dir(&top_abs, &module.root).is_some());
    let wanted = Walk {
        matcher: Matcher::new(&begin.cleaned),
        prefix: begin.prefix,
        home,
    };
    walk(session, matched, &wanted, &begin.top)
}

/// Go's `MatchDirs` without modules: the directories that the pattern
/// of `matched`, which has a wildcard, names, as Go writes them.
pub fn walk_dirs<F: Files>(
    session: &mut Session<'_, F>,
    matched: &mut Matched,
) -> Step<Vec<String>> {
    let pattern = matched.pattern.text.clone();
    let begin = Begin::of(&pattern);
    let wanted = Walk {
        matcher: Matcher::new(&begin.cleaned),
        prefix: begin.prefix,
        home: None,
    };
    walk(session, matched, &wanted, &begin.top)
}

/// Where the walk for a pattern with a wildcard begins: what Go's
/// `MatchDirs` makes of the pattern before it walks.
struct Begin {
    /// The pattern as the directories are matched against it.
    cleaned: String,
    /// What Go writes before the path of a directory it found.
    prefix: &'static str,
    /// The directory that the walk starts in, as it is written.
    top: String,
}

impl Begin {
    /// The beginning of the walk for `pattern`, which is clean and has
    /// a wildcard, so it does not clean to a dot.
    fn of(pattern: &str) -> Self {
        let mut cleaned = clean(pattern);
        let prefix = if pattern.starts_with("./") {
            cleaned = format!("./{cleaned}");
            "./"
        } else {
            ""
        };
        let wild = cleaned.find("...").unwrap_or(cleaned.len());
        let before = cleaned.get(..wild).unwrap_or_default();
        let top = before
            .rsplit_once('/')
            .map_or("", |(dir, _)| if dir.is_empty() { "/" } else { dir })
            .to_owned();
        Self {
            cleaned,
            prefix,
            top,
        }
    }
}

/// Walks the directories under `top` as Go's `MatchDirs` does and
/// gives those that match.
fn walk<F: Files>(
    session: &mut Session<'_, F>,
    matched: &mut Matched,
    walk: &Walk,
    top: &str,
) -> Step<Vec<String>> {
    let shown_top = clean(top);
    let top_abs = session.request.absolute(&shown_top);
    if !session.tree.is_dir(&top_abs)? {
        let is_blocked = session.exists(&top_abs)? || session.tree.is_under_file(&top_abs)?;
        let reason = if is_blocked {
            "not a directory"
        } else {
            "no such file or directory"
        };
        let asked = top.trim_end_matches('/');
        matched.fail_with(format!("lstat {asked}/: {reason}"));
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    let mut pending = vec![(shown_top, true)];
    while let Some((shown, is_top)) = pending.pop() {
        let name = base(&shown);
        let is_hidden = name.starts_with('.') && name != "." && name != "..";
        if is_hidden || name.starts_with('_') || name == "testdata" {
            continue;
        }
        let abs = session.request.absolute(&shown);
        if walk.hides(&session.mains.modules, &abs) {
            continue;
        }
        // With modules a module in a directory below is passed over.
        let has_modules = !session.mains.is_empty();
        if has_modules && !is_top && session.tree.is_file(&join(&abs, "go.mod"))? {
            continue;
        }
        let Some(id) = session.tree.open(&abs)? else {
            continue;
        };
        let below = session.tree.dir(id).map_or_else(Vec::new, |dir| {
            let dirs = dir.entries.iter().filter(|entry| entry.kind == Kind::Dir);
            dirs.rev()
                .map(|entry| (join_shown(&shown, &entry.name), false))
                .collect()
        });
        pending.extend(below);
        let named = format!("{}{shown}", walk.prefix);
        if !walk.matcher.matches(&named) {
            continue;
        }
        let package = session.import_walked(&abs)?;
        let is_empty = package.is_some_and(|package| {
            matches!(package.fault, Some(Fault::NoGo(_)))
                && package.listed(List::InvalidGo).next().is_none()
        });
        if !is_empty {
            found.push(named);
        }
    }
    Ok(found)
}

/// The packages of one pattern.
fn match_pattern<F: Files>(session: &mut Session<'_, F>, pattern: Pattern) -> Step<Matched> {
    let mut matched = Matched::of(pattern);
    let pattern = &matched.pattern;
    if pattern.is_meta() || (pattern.is_wild() && !pattern.is_local()) {
        return Err(NeedsGo::Pattern(pattern.text.clone()));
    }
    if !pattern.is_local() {
        matched.packages.push(pattern.text.clone());
        return Ok(matched);
    }
    let is_literal = pattern.is_literal();
    let dirs = if is_literal {
        vec![pattern.text.to_string()]
    } else {
        match_dirs(session, &mut matched)?
    };
    for dir in dirs {
        match resolve_local(session, &dir)? {
            Resolved::Package(path) => matched.packages.push(path.into()),
            Resolved::Passed(text) if is_literal => matched.fail_with(text.into()),
            Resolved::Passed(_) => {}
            Resolved::Fault(fault) => matched.fail(fault),
        }
    }
    Ok(matched)
}

/// The packages that the patterns of the request name, where `one`
/// finds those of one pattern.
pub fn matches_with<F, M>(session: &mut Session<'_, F>, one: M) -> Step<Vec<Matched>>
where
    F: Files,
    M: Fn(&mut Session<'_, F>, Pattern) -> Step<Matched>,
{
    let written = session.request.patterns;
    if written.is_empty() {
        return Ok(vec![one(session, Pattern::clean("."))?]);
    }
    written
        .iter()
        .map(|pattern| one(session, Pattern::clean(pattern)))
        .collect()
}

/// The packages that the patterns of the request name with modules.
pub fn matches<F: Files>(session: &mut Session<'_, F>) -> Step<Vec<Matched>> {
    matches_with(session, match_pattern)
}

/// What a walk looks for.
struct Walk {
    /// What a directory has to match.
    matcher: Matcher,
    /// What Go writes before the path of a directory it found.
    prefix: &'static str,
    /// The place of the main module whose `ignore` lines count, none
    /// where the walk starts in no main module.
    home: Option<usize>,
}

impl Walk {
    /// Whether an `ignore` line of one of `modules` keeps the directory
    /// `abs` out.
    fn hides(&self, modules: &[Module], abs: &str) -> bool {
        self.home
            .and_then(|home| modules.get(home))
            .is_some_and(|module| {
                in_dir(abs, &module.root).is_some_and(|dir| module.ignores.hides(dir))
            })
    }
}

/// The path of the entry `name` of the directory `shown`, as Go's
/// `filepath.Join` writes it during a walk.
fn join_shown(shown: &str, name: &str) -> String {
    if shown == "." {
        name.into()
    } else {
        join(shown, name)
    }
}
