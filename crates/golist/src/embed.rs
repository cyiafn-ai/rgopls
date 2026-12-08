//! The files of a package's `//go:embed` patterns: Go's `resolveEmbed`.

use std::collections::{BTreeSet, HashSet};

use gopath::join;

use super::files::{Files, Kind};
use super::glob::matches as matches_pattern;
use super::glob::{glob, quote_glob};
use super::modpath::is_file_path;
use super::needs::{NeedsGo, Step};
use super::paths::{base, parent, trim_path_prefix};
use super::tree::Tree;

/// What the `//go:embed` patterns of a package give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Embedded {
    /// The files that the patterns match, sorted.
    Files(Vec<Box<str>>),
    /// The first pattern that cannot be resolved.
    Fault {
        /// The pattern.
        pattern: Box<str>,
        /// What is wrong, in Go's words.
        text: Box<str>,
    },
}

/// Why the resolving of a pattern stops.
enum Stop {
    /// Only the `go` command can go on.
    NeedsGo(NeedsGo),
    /// Go refuses the pattern, in these words.
    Refused(String),
}

impl From<NeedsGo> for Stop {
    fn from(reason: NeedsGo) -> Self {
        Self::NeedsGo(reason)
    }
}

/// Go's refusal to embed `what`, a file or a directory, at `shown`.
fn refuse<T>(what: &str, shown: &str, why: &str) -> Result<T, Stop> {
    Err(Stop::Refused(format!("cannot embed {what} {shown}: {why}")))
}

/// Go's `fs.ValidPath` for a pattern, which also may not be `.`.
fn is_valid_pattern(pattern: &str) -> bool {
    pattern
        .split('/')
        .all(|element| !matches!(element, "" | "." | ".."))
}

/// Go's `isBadEmbedName`: a name that no embedded file may have.
fn is_bad_name(name: &str) -> bool {
    !is_file_path(name) || matches!(name, "" | ".bzr" | ".hg" | ".git" | ".svn")
}

/// A file or directory under a matched directory that is still to be
/// looked at.
struct Pending {
    /// Its path.
    path: String,
    /// What it is.
    kind: Kind,
}

/// The files that one pattern has matched so far.
struct Matching<'t, 'f, F> {
    /// The directories read.
    tree: &'t mut Tree<'f, F>,
    /// The directory of the package.
    dir: &'t str,
    /// The directories above matched files that were found fit.
    fit: HashSet<String>,
    /// The files of this pattern, relative to the package.
    list: BTreeSet<Box<str>>,
}

impl<F: Files> Matching<'_, '_, F> {
    /// The path of `file` as the package sees it.
    fn relative<'p>(&self, file: &'p str) -> &'p str {
        trim_path_prefix(file, self.dir)
    }

    /// Checks the directories from a matched path up to the package:
    /// none may be in another module or have a bad name. Go also asks
    /// whether one of them is a file, which nothing that was found in a
    /// directory can be under.
    fn check_way(&mut self, file: &str, what: &str) -> Result<(), Stop> {
        let shown = self.relative(file);
        let mut at = file;
        while at.len() > self.dir.len() && !self.fit.contains(at) {
            if self.tree.kind(&join(at, "go.mod"))?.is_some() {
                return refuse(what, shown, "in different module");
            }
            self.fit.insert(at.into());
            let name = base(at);
            let place = if at == file {
                "invalid name"
            } else {
                "in invalid directory"
            };
            if is_bad_name(name) {
                return refuse(what, shown, &format!("{place} {name}"));
            }
            at = parent(at);
        }
        Ok(())
    }

    /// The entries of the directory `path`, last first, each with its
    /// path.
    fn below(&mut self, path: &str) -> Step<Vec<Pending>> {
        let id = self.tree.open(path)?;
        let dir = id.and_then(|id| self.tree.dir(id));
        let entries = dir.map_or(&[][..], |dir| &dir.entries);
        let below = entries.iter().rev();
        Ok(below
            .map(|entry| Pending {
                path: join(path, &entry.name),
                kind: entry.kind,
            })
            .collect())
    }

    /// Adds the files under the matched directory `top`, as Go's walk
    /// over it does. With `all` the files that start with `.` or `_`
    /// are taken too.
    fn add_dir(&mut self, top: &str, all: bool) -> Result<(), Stop> {
        let mut is_empty = true;
        let mut pending = vec![Pending {
            path: top.to_owned(),
            kind: Kind::Dir,
        }];
        while let Some(Pending { path, kind }) = pending.pop() {
            let name = base(&path);
            let is_dotted = name.starts_with(['.', '_']);
            let is_left_out = path != top && (is_bad_name(name) || (is_dotted && !all));
            if is_left_out && (kind == Kind::Dir || is_dotted) {
                continue;
            }
            if is_left_out {
                return refuse(
                    "file",
                    self.relative(&path),
                    &format!("invalid name {name}"),
                );
            }
            match kind {
                Kind::File => {
                    is_empty = false;
                    self.list.insert(self.relative(&path).into());
                }
                Kind::Dir if self.tree.kind(&join(&path, "go.mod"))?.is_none() => {
                    let below = self.below(&path)?;
                    pending.extend(below);
                }
                Kind::Dir | Kind::Other => {}
            }
        }
        if is_empty {
            return refuse(
                "directory",
                self.relative(top),
                "contains no embeddable files",
            );
        }
        Ok(())
    }

    /// Resolves one pattern.
    fn resolve(&mut self, pattern: &str) -> Result<(), Stop> {
        let stripped = pattern.strip_prefix("all:");
        let all = stripped.is_some();
        let shell = stripped.unwrap_or(pattern);
        if matches_pattern(shell.as_bytes(), b"").is_err()
            || shell == "."
            || !is_valid_pattern(shell)
        {
            return Err(Stop::Refused("invalid pattern syntax".into()));
        }
        let asked = format!("{}/{shell}", quote_glob(self.dir));
        let Ok(found) = glob(self.tree, &asked)? else {
            return Err(Stop::Refused("syntax error in pattern".into()));
        };
        for file in found {
            let kind = self.tree.kind(&file)?;
            let what = if kind == Some(Kind::Dir) {
                "directory"
            } else {
                "file"
            };
            self.check_way(&file, what)?;
            match kind {
                Some(Kind::Dir) => self.add_dir(&file, all)?,
                Some(Kind::File | Kind::Other) | None => {
                    self.list.insert(self.relative(&file).into());
                }
            }
        }
        if self.list.is_empty() {
            return Err(Stop::Refused("no matching files found".into()));
        }
        Ok(())
    }
}

/// The files in the package directory `dir` that `patterns` match, or
/// the first pattern that cannot be resolved.
pub fn resolve_embed<F: Files>(
    tree: &mut Tree<'_, F>,
    dir: &str,
    patterns: &[&str],
) -> Step<Embedded> {
    let mut files = BTreeSet::new();
    let mut matching = Matching {
        tree,
        dir,
        fit: HashSet::new(),
        list: BTreeSet::new(),
    };
    for pattern in patterns {
        matching.list.clear();
        match matching.resolve(pattern) {
            Ok(()) => files.append(&mut matching.list),
            Err(Stop::NeedsGo(reason)) => return Err(reason),
            Err(Stop::Refused(text)) => {
                return Ok(Embedded::Fault {
                    pattern: (*pattern).into(),
                    text: text.into(),
                });
            }
        }
    }
    Ok(Embedded::Files(files.into_iter().collect()))
}
