//! The graph of what the modules require of each other: Go's
//! `readModGraph`, and the version of each module that it selects.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use super::files::Files;
use super::gomod::{Module, Root};
use super::modcache::Release;
use super::modules::{Read, Trouble, summary};
use super::needs::Step;
use super::session::Session;
use super::summary::toolchain_summary;
use gover::{is_toolchain, mod_compare};

/// The modules that the build may take packages from.
#[derive(Debug, Default)]
pub struct Graph {
    /// The highest version of each module path that a `go.mod` file
    /// which was read asks for: Go's minimal version selection. A main
    /// module is never among them: the build takes it as it is.
    selected: HashMap<Box<str>, Box<str>>,
    /// The modules whose `go.mod` file was read into the graph.
    read: HashSet<Release>,
    /// Why the `go.mod` file of a module could not be read: that of the
    /// first such module, breadth first from the main module, as the
    /// `go` command reports it.
    trouble: Option<Trouble>,
    /// Whether a `go.mod` file that the graph needs is not in the
    /// module cache. The `go` command downloads it and reads on.
    downloads: bool,
}

/// How far below a module the `go.mod` files are read: Go's
/// `modPruning` of a module in the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Depth {
    /// The file of the module alone, where it names everything the
    /// module builds with. Below a module for a Go older than 1.17
    /// every file is read.
    Alone,
    /// The file of the module and those of the modules it names, each
    /// read as far as its own Go version asks. A workspace reads a
    /// module so where its modules require a lower version of it.
    Named,
    /// Every file below the module.
    Whole,
}

/// What a main module asks of the graph.
struct Start {
    /// What it requires, of Go too.
    requires: Vec<Release>,
    /// How far each module it requires is read.
    depth: Depth,
}

impl Start {
    /// What the main module `module` asks. Go's graph has what a module
    /// of a workspace requires in the order of its `go.mod` file, and
    /// what one main module requires sorted.
    fn of(module: &Module, is_workspace: bool) -> Self {
        let mut roots: Vec<&Root> = module.roots.iter().collect();
        if is_workspace {
            roots.sort_by_key(|root| root.place);
        }
        let required = roots.into_iter().map(|root| root.release.clone());
        Self {
            requires: required.chain(module.go_roots()).collect(),
            depth: if module.is_pruned() {
                Depth::Alone
            } else {
                Depth::Whole
            },
        }
    }
}

/// A graph while it is read.
#[derive(Default)]
struct Reading {
    /// What will be the graph.
    graph: Graph,
    /// The paths of the main modules.
    mains: HashSet<Box<str>>,
    /// The `go.mod` file of each module that was asked for.
    read: HashMap<Release, Read>,
    /// The modules still to read, each with how far.
    pending: VecDeque<(Release, Depth)>,
    /// What was put among the pending ones.
    queued: HashSet<(Release, Depth)>,
}

impl Reading {
    /// Notes that a `go.mod` file asks for `release`.
    fn select(&mut self, release: &Release) {
        if self.mains.contains(&release.path) {
            return;
        }
        let selected = &mut self.graph.selected;
        let is_higher = selected.get(&release.path).is_none_or(|known| {
            mod_compare(&release.path, known, &release.version) == Ordering::Less
        });
        if is_higher {
            selected.insert(release.path.clone(), release.version.clone());
        }
    }

    /// Puts `release` among the modules to read.
    fn enqueue(&mut self, release: &Release, depth: Depth) {
        if self.queued.insert((release.clone(), depth)) {
            self.pending.push_back((release.clone(), depth));
        }
    }

    /// Reads the `go.mod` file of `release` and notes what it asks for,
    /// and puts the modules it names among those to read as far as
    /// `depth` says.
    fn read<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        release: &Release,
        depth: Depth,
    ) -> Step<()> {
        let known = self.read.get(release).cloned();
        let is_new = known.is_none();
        let found = match known {
            Some(found) => found,
            None if is_toolchain(&release.path) => Ok(Rc::new(toolchain_summary(release))),
            None => summary(session, release)?,
        };
        if is_new {
            let asked = found.iter().flat_map(|summary| &summary.requires);
            asked.for_each(|required| self.select(required));
            self.read.insert(release.clone(), found.clone());
        }
        let Ok(summary) = found else {
            return Ok(());
        };
        let below = match (depth, summary.is_pruned()) {
            (Depth::Alone, true) => None,
            (Depth::Named, true) => Some(Depth::Alone),
            (Depth::Whole, _) | (Depth::Alone | Depth::Named, false) => Some(Depth::Whole),
        };
        for required in below.iter().flat_map(|_| &summary.requires) {
            self.enqueue(required, below.unwrap_or(depth));
        }
        Ok(())
    }

    /// Reads every module that is among those to read.
    fn drain<F: Files>(&mut self, session: &mut Session<'_, F>) -> Step<()> {
        while let Some((release, depth)) = self.pending.pop_front() {
            self.read(session, &release, depth)?;
        }
        Ok(())
    }

    /// The module that the build takes in place of `required`, where
    /// that is a higher version of it than this one. There is none for
    /// a main module, which has no version that the build takes.
    fn above(&self, required: &Release) -> Option<Release> {
        let selected = self.graph.selected.get(&required.path)?;
        let is_above = mod_compare(&required.path, &required.version, selected) == Ordering::Less;
        is_above.then(|| Release::new(&required.path, selected))
    }

    /// What has to be read for the module `path`, which was read
    /// before: the version the build takes now where that is another
    /// one, or the higher versions of what that version names.
    fn again(&self, path: &str, seen: &HashSet<Release>) -> Vec<Release> {
        let selected = self.graph.selected.get(path);
        let Some(taken) = selected.map(|version| Release::new(path, version)) else {
            return Vec::new();
        };
        if !seen.contains(&taken) {
            return vec![taken];
        }
        let read = self.read.get(&taken).and_then(|read| read.as_ref().ok());
        let named = read.into_iter().flat_map(|summary| &summary.requires);
        named.filter_map(|required| self.above(required)).collect()
    }

    /// Go's second reading for a workspace. Where the build takes a
    /// higher version of a module than a main module requires, what
    /// the main module names no longer says what its packages build
    /// with. So the higher version is read with the modules it names,
    /// and the same holds below it, until nothing new is taken.
    fn reload<F: Files>(&mut self, session: &mut Session<'_, F>, starts: &[Start]) -> Step<()> {
        let mut seen: HashSet<Release> = HashSet::new();
        let mut reloaded: Vec<Release> = Vec::new();
        loop {
            let of_mains = starts.iter().flat_map(|start| &start.requires);
            let mut needed: Vec<Release> = of_mains.filter_map(|r| self.above(r)).collect();
            let paths = reloaded.iter().map(|release| &release.path);
            needed.extend(paths.flat_map(|path| self.again(path, &seen)));
            needed.retain(|release| seen.insert(release.clone()));
            if needed.is_empty() {
                return Ok(());
            }
            for release in &needed {
                self.enqueue(release, Depth::Named);
            }
            reloaded.append(&mut needed);
            self.drain(session)?;
        }
    }

    /// The trouble of the first module whose `go.mod` file could not be
    /// read, in the order of Go's `FindPath`: breadth first from
    /// `roots`, the modules that each file names in its order.
    fn first_trouble(&self, roots: &[&Release]) -> Option<Trouble> {
        let mut seen: HashSet<&Release> = roots.iter().copied().collect();
        let mut pending: VecDeque<&Release> = roots.iter().copied().collect();
        while let Some(release) = pending.pop_front() {
            match self.read.get(release) {
                Some(Err(trouble)) => return Some(*trouble),
                Some(Ok(summary)) => {
                    let unseen = summary.requires.iter().filter(|next| seen.insert(next));
                    pending.extend(unseen);
                }
                None => {}
            }
        }
        None
    }
}

impl Graph {
    /// Reads the graph of the main modules of `session`: the `go.mod`
    /// file of every module they require, and below a module that was
    /// written for a Go older than 1.17 every file there is.
    ///
    /// The trouble that is kept is the first one from the modules that
    /// the main modules name, in Go's order: the main modules sorted
    /// by their paths, and the lines of each `go.mod` file. A file
    /// that the `go` command would download is the trouble of a
    /// workspace wherever it comes: the `go` command asks a server for
    /// it before it looks for the first trouble. A missing hash leaves
    /// the workspace to the `go` command as well. So the order tells
    /// a file for a newer Go, which stops the `go` command, from a
    /// file that it cannot get, which is the error of a package.
    pub(crate) fn read<F: Files>(session: &mut Session<'_, F>) -> Step<Self> {
        let mains = &session.mains;
        // The roots of Go's graph are the main modules sorted by path.
        let mut sorted: Vec<&Module> = mains.modules.iter().collect();
        sorted.sort_by(|one, other| one.path.cmp(&other.path));
        let is_workspace = mains.is_workspace();
        let starts = sorted.into_iter();
        let starts: Vec<Start> = starts.map(|main| Start::of(main, is_workspace)).collect();
        let paths = mains.modules.iter().map(|module| module.path.clone());
        let mut reading = Reading {
            mains: paths.collect(),
            ..Reading::default()
        };
        for start in &starts {
            for root in &start.requires {
                reading.select(root);
                reading.enqueue(root, start.depth);
            }
        }
        reading.drain(session)?;
        if session.mains.is_workspace() {
            reading.reload(session, &starts)?;
        }
        let is_absent = |read: &Read| matches!(read, Err(Trouble::Download));
        reading.graph.downloads = reading.read.values().any(is_absent);
        let roots: Vec<&Release> = starts.iter().flat_map(|start| &start.requires).collect();
        reading.graph.trouble = if session.mains.is_workspace() && reading.graph.downloads {
            Some(Trouble::Download)
        } else {
            reading.first_trouble(&roots)
        };
        let whole = reading.read.into_iter().filter(|(_, read)| read.is_ok());
        reading.graph.read = whole.map(|(release, _)| release).collect();
        Ok(reading.graph)
    }

    /// Why the `go.mod` file of a module could not be read, where one
    /// could not: the error that the `go` command has for the graph.
    pub(crate) const fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    /// Whether the `go` command downloads a `go.mod` file to read the
    /// graph.
    pub(crate) const fn downloads(&self) -> bool {
        self.downloads
    }

    /// Whether the `go.mod` file of `release` was read into the graph,
    /// so that the graph has what the module requires: Go's
    /// `RequiredBy`.
    pub(crate) fn has_read(&self, release: &Release) -> bool {
        self.read.contains(release)
    }

    /// Every module with the version that the build takes: Go's
    /// `BuildList` without the main modules.
    pub(crate) fn build_list(&self) -> Vec<Release> {
        sorted(&self.selected)
    }

    /// The version of the module `path` that the build takes: Go's
    /// `Selected`, or `None` where no `go.mod` file asks for the module
    /// and for a main module of a workspace.
    pub(crate) fn selected(&self, path: &str) -> Option<&str> {
        self.selected.get(path).map(|version| &**version)
    }
}

/// The modules of `selected` at their versions, by path: Go's
/// `BuildList` after the main modules. Its walks take the first module
/// that matches, so the order counts.
pub fn sorted(selected: &HashMap<Box<str>, Box<str>>) -> Vec<Release> {
    let mut list: Vec<Release> = selected
        .iter()
        .map(|(path, version)| Release::new(path, version))
        .collect();
    list.sort_unstable_by(|one, other| one.path.cmp(&other.path));
    list
}
