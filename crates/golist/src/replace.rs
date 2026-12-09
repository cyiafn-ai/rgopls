//! The `replace` lines of the main modules that put a directory in the
//! place of a module: Go's `Replacement`, and what the `go` command
//! makes of such lines when it starts.
//!
//! Every reason to leave a file with such lines to the `go` command is
//! found when the file is read, from its text and from whether the
//! directory has a `go.mod` file. The `go` command meets some of them
//! only when it looks a module up, so a listing it would answer may be
//! left to it. A caller that compares reasons can tell them from the
//! files alone.

use std::cmp::Ordering;
use std::collections::HashMap;

use gomodfile::{File, Replace, path_major};
use gopath::{clean, is_abs, join};
use gover::{is_toolchain, mod_compare};

use super::files::Files;
use super::gomod::{Module, is_spelled, text};
use super::modcache::{Release, is_full};
use super::needs::{NeedsGo, Step};
use super::paths::relative;
use super::summary::summarise;
use super::tree::Tree;

/// What a pseudo-version that stands for no commit goes on with after
/// its major version: Go's `ZeroPseudoVersion`.
const ZERO_PSEUDO: &str = ".0.0-00010101000000-000000000000";

/// A `replace` line of a main module whose right side is a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The module the line is for, at one version or, where the line
    /// names none, at every version.
    pub old: Release,
    /// The directory as the line spells it.
    pub written: Box<str>,
    /// The directory, a relative one seen from the directory of the
    /// `go.mod` file.
    pub dir: Box<str>,
}

/// The `replace` line `replace` of `file`, whose bytes are `data` and
/// whose directory is `root`. A line that puts a version of a module
/// in the place of another is not done here. Nor is a line the `go`
/// command first asks a server about, for a version that is not
/// written in full, or one whose directory it has two names for.
fn line(file: &File, data: &[u8], root: &str, replace: &Replace) -> Step<Line> {
    let path = text(file, replace.old.path)?;
    let version = text(file, replace.old.version)?;
    let written = text(file, replace.new.path)?;
    let source = file.syntax.line(replace.syntax);
    let source = source.and_then(|line| data.get(line.start.byte()..line.end.byte()));
    let is_whole = version.is_empty()
        || (is_full(version) && source.is_some_and(|source| is_spelled(source, version)));
    let has_version = !file.syntax.text(replace.new.version).is_empty();
    let is_odd = is_abs(written) && clean(written) != written;
    if has_version || !is_whole || is_odd || is_toolchain(path) {
        return Err(NeedsGo::Directive("replace"));
    }
    let dir = if is_abs(written) {
        written.into()
    } else {
        join(root, written)
    };
    Ok(Line {
        old: Release::new(path, version),
        written: written.into(),
        dir: dir.into(),
    })
}

/// The `replace` lines of one `go.mod` file.
#[derive(Debug, Default)]
pub struct Lines {
    /// The lines, each for a module or a version of one that no line
    /// before it is for.
    pub taken: Vec<Line>,
    /// Whether two lines put two directories in the place of one
    /// module. The `go` command stops over that when it has read the
    /// file and before it looks at the module path.
    pub clash: bool,
    /// The first directory of a line that has no `go.mod` file, or one
    /// that is not read here. The `go` command reads the file only for
    /// a module of the graph, and there is no graph where no main
    /// module requires a module.
    pub unread: Option<Box<str>>,
}

/// The `replace` lines of `file`, whose bytes are `data` and whose
/// directory is `root`, for a toolchain of the version `local`: Go's
/// `toReplaceMap`. What is no directory is left to the `go` command,
/// which gives every import that could be in it an error. A directory
/// without a `go.mod` file that can be read here is noted. The `go`
/// command gives the packages that need such a module an error, or
/// reads the file with a parser that passes over more.
pub fn lines<F: Files>(
    tree: &mut Tree<'_, F>,
    file: &File,
    data: &[u8],
    root: &str,
    local: &str,
) -> Step<Lines> {
    let mut lines = Lines::default();
    for replace in &file.replaces {
        let line = line(file, data, root, replace)?;
        match lines.taken.iter().find(|known| known.old == line.old) {
            Some(known) => lines.clash |= known.written != line.written,
            None => lines.taken.push(line),
        }
    }
    for line in &lines.taken {
        if !tree.is_dir(&line.dir)? {
            return Err(NeedsGo::Replacement(line.dir.clone()));
        }
        let name = join(&line.dir, "go.mod");
        let is_read = tree.is_file(&name)? && summarise(&tree.read(&name)?, None, local).is_some();
        if !is_read && lines.unread.is_none() {
            lines.unread = Some(line.dir.clone());
        }
    }
    Ok(lines)
}

/// What stands in the place of a module: a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The directory as `go list` names it: as the line spells it, or
    /// in a workspace a relative one as seen from the `go.work` file.
    pub shown: Box<str>,
    /// The directory.
    pub dir: Box<str>,
}

/// A version that a module has a line for, or no version for a line
/// of every version, and what the line puts in the module's place.
type Versioned = (Box<str>, Target);

/// The `replace` lines of all main modules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Replacements {
    /// For each module path, the versions with a line and what
    /// replaces each. A line for every version has no version.
    targets: HashMap<Box<str>, Vec<Versioned>>,
    /// The highest version that each module is replaced at, by path,
    /// with no version where every line is for all versions: Go's
    /// `highestReplaced`.
    highest: Vec<Release>,
}

/// Go's `ToDirectoryPath` for a relative path that is clean: one that
/// does not say it is a directory gets `./` in front.
fn directory_path(path: String) -> String {
    if gomodfile::is_directory_path(path.as_bytes()) {
        path
    } else {
        format!("./{path}")
    }
}

/// The line that the `go` command takes for `old`, the left side of a
/// line of one of `modules`: Go's `replacementFrom`. Each module is
/// asked for a line of that version, then for one of every version,
/// and the last module with a line wins. The `go` command complains
/// where a line of that version comes after another module's line
/// that is spelled another way, and stops when the listing is done.
/// It also stops, at once, over two modules with lines for `old` that
/// name two directories.
fn winner<'m>(modules: &'m [Module], old: &Release) -> Step<Option<&'m Line>> {
    let mut found: Option<&Line> = None;
    let mut same: Option<&Line> = None;
    for module in modules {
        let lines = || module.replaces.iter();
        let exact = lines().find(|line| line.old == *old);
        if let (Some(line), Some(earlier)) = (exact, same)
            && line.dir != earlier.dir
        {
            return Err(NeedsGo::WorkStops);
        }
        same = exact.or(same);
        let for_all =
            || lines().find(|line| line.old.path == old.path && line.old.version.is_empty());
        let Some(line) = exact.or_else(for_all) else {
            continue;
        };
        let is_exact = !line.old.version.is_empty();
        if is_exact && found.is_some_and(|earlier| earlier.written != line.written) {
            return Err(NeedsGo::WorkStops);
        }
        found = Some(line);
    }
    Ok(found)
}

/// Whether the lines of `modules` put one directory in the place of
/// two modules. The `go` command stops over that when it has loaded
/// the packages and chose both modules.
fn shares(modules: &[Module]) -> bool {
    let mut first: HashMap<&str, &str> = HashMap::new();
    let mut lines = modules.iter().flat_map(|module| &module.replaces);
    lines.any(|line| {
        first
            .insert(&line.dir, &line.old.path)
            .is_some_and(|old| *old != *line.old.path)
    })
}

/// Orders two versions that a module is replaced at. No version, which
/// is a line for all versions, is below every version.
fn by_version(path: &str, one: &str, other: &str) -> Ordering {
    match (one.is_empty(), other.is_empty()) {
        (false, false) => mod_compare(path, one, other),
        (is_all, other_is_all) => other_is_all.cmp(&is_all),
    }
}

impl Replacements {
    /// The lines of the main modules `modules`, which are those of the
    /// `go.work` file in `work_dir` or one module that is alone.
    pub(crate) fn new(modules: &[Module], work_dir: Option<&str>) -> Step<Self> {
        if shares(modules) {
            return Err(work_dir.map_or(NeedsGo::Stops, |_| NeedsGo::WorkStops));
        }
        let mut found = Self::default();
        for line in modules.iter().flat_map(|module| &module.replaces) {
            let old = &line.old;
            let versions = found.targets.entry(old.path.clone()).or_default();
            if versions.iter().any(|(version, _)| *version == old.version) {
                continue;
            }
            let taken = winner(modules, old)?.ok_or(NeedsGo::Internal)?;
            let shown = match work_dir {
                Some(work_dir) if !is_abs(&taken.written) => {
                    directory_path(relative(work_dir, &taken.dir)).into()
                }
                Some(_) | None => taken.written.clone(),
            };
            let dir = taken.dir.clone();
            versions.push((old.version.clone(), Target { shown, dir }));
        }
        let highest = found.targets.iter().filter_map(|(path, versions)| {
            let versions = versions.iter().map(|(version, _)| version);
            let highest = versions.max_by(|one, other| by_version(path, one, other))?;
            Some(Release::new(path, highest))
        });
        found.highest = highest.collect();
        found
            .highest
            .sort_by(|one, other| one.path.cmp(&other.path));
        Ok(found)
    }

    /// What replaces `release`: Go's `Replacement`. A line for its
    /// version comes before a line for every version.
    pub(crate) fn of(&self, release: &Release) -> Option<&Target> {
        let versions = self.targets.get(&release.path)?;
        let of = |wanted: &str| {
            let mut versions = versions.iter();
            versions.find_map(|(version, target)| (**version == *wanted).then_some(target))
        };
        of(&release.version).or_else(|| of(""))
    }

    /// The modules with a line whose path starts the import path
    /// `path`, each at the highest version it is replaced at, the
    /// longest module path first. A module that is replaced at every
    /// version alone is at the lowest version there can be of its
    /// major version.
    pub(crate) fn holders(&self, path: &str) -> Vec<Release> {
        let starts = |module: &str| {
            let rest = path.strip_prefix(module);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let replaced = self.highest.iter().filter(|release| starts(&release.path));
        let mut holders: Vec<Release> = replaced
            .map(|release| {
                if release.version.is_empty() {
                    Release::new(&release.path, &zero_pseudo(&release.path))
                } else {
                    release.clone()
                }
            })
            .collect();
        holders.sort_by_key(|release| std::cmp::Reverse(release.path.len()));
        holders
    }
}

/// Go's `ZeroPseudoVersion` for the major version of the module
/// `path`: a version below every real one.
fn zero_pseudo(path: &str) -> String {
    let major = path_major(path.as_bytes()).unwrap_or_default();
    let major = major.get(1..).filter(|major| !major.is_empty());
    format!("{}{ZERO_PSEUDO}", major.unwrap_or("v0"))
}

/// Whether `version` is one that [`zero_pseudo`] makes: Go's
/// `IsZeroPseudoVersion`.
pub fn is_zero_pseudo(version: &str) -> bool {
    version.strip_suffix(ZERO_PSEUDO) == Some(gosemver::major(version))
}

#[cfg(test)]
mod tests {
    use super::{directory_path, is_zero_pseudo, zero_pseudo};

    #[test]
    fn a_zero_pseudo_version_has_the_major_version_of_the_path() {
        for (path, wanted) in [
            ("example.com/x", "v0.0.0-00010101000000-000000000000"),
            ("example.com/x/v2", "v2.0.0-00010101000000-000000000000"),
            ("gopkg.in/yaml.v3", "v3.0.0-00010101000000-000000000000"),
            ("example.com/x/v1", "v0.0.0-00010101000000-000000000000"),
            ("local", "v0.0.0-00010101000000-000000000000"),
        ] {
            assert_eq!(zero_pseudo(path), wanted, "{path}");
            assert!(is_zero_pseudo(wanted), "{wanted}");
        }
        assert!(!is_zero_pseudo("v1.0.0-00010101000000-000000000001"));
        assert!(!is_zero_pseudo("v1.2.0"));
    }

    #[test]
    fn a_relative_path_says_that_it_is_a_directory() {
        for (path, wanted) in [("b/x", "./b/x"), ("../r", "../r"), (".", "."), ("..", "..")] {
            assert_eq!(directory_path(path.into()), wanted);
        }
    }
}
