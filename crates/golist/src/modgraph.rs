//! The graph of what the modules require of each other: Go's
//! `readModGraph`, and the version of each module that it selects.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use super::files::Files;
use super::gover::{is_toolchain, mod_compare};
use super::modcache::Release;
use super::modules::{Read, Trouble, summary, toolchain_summary};
use super::needs::Step;
use super::session::Session;

/// The modules that the build may take packages from.
#[derive(Debug, Default)]
pub struct Graph {
    /// The highest version of each module path that a `go.mod` file
    /// which was read asks for: Go's minimal version selection.
    selected: HashMap<Box<str>, Box<str>>,
    /// Why the `go.mod` file of a module could not be read: that of the
    /// first such module, breadth first from the main module, as the
    /// `go` command reports it.
    trouble: Option<Trouble>,
    /// Whether a `go.mod` file that the graph needs is not in the
    /// module cache. The `go` command downloads it and reads on.
    downloads: bool,
}

/// A graph while it is read.
struct Reading {
    /// What will be the graph.
    graph: Graph,
    /// The `go.mod` file of each module that was asked for.
    read: HashMap<Release, Read>,
    /// The modules still to read, each with whether everything below it
    /// is read too.
    pending: VecDeque<(Release, bool)>,
    /// What was put among the pending ones.
    queued: HashSet<(Release, bool)>,
}

impl Reading {
    /// Notes that a `go.mod` file asks for `release`.
    fn select(&mut self, release: &Release) {
        let selected = &mut self.graph.selected;
        let is_higher = selected.get(&release.path).is_none_or(|known| {
            mod_compare(&release.path, known, &release.version) == Ordering::Less
        });
        if is_higher {
            selected.insert(release.path.clone(), release.version.clone());
        }
    }

    /// Puts `release` among the modules to read.
    fn enqueue(&mut self, release: &Release, is_deep: bool) {
        if self.queued.insert((release.clone(), is_deep)) {
            self.pending.push_back((release.clone(), is_deep));
        }
    }

    /// Reads the `go.mod` file of `release` and notes what it asks for.
    /// With `is_deep`, or for a module that does not name everything it
    /// builds with, the modules it asks for are read as well.
    fn read<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        release: &Release,
        is_deep: bool,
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
        let is_whole = is_toolchain(&release.path) || summary.is_pruned();
        if is_deep || !is_whole {
            for required in &summary.requires {
                self.enqueue(required, true);
            }
        }
        Ok(())
    }

    /// The trouble of the first module whose `go.mod` file could not be
    /// read, in the order of Go's `FindPath`: breadth first from
    /// `roots`, the modules that each file names in its order.
    fn first_trouble(&self, roots: &[Release]) -> Option<Trouble> {
        let mut seen: HashSet<&Release> = roots.iter().collect();
        let mut pending: VecDeque<&Release> = roots.iter().collect();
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
    /// Reads the graph of the main module of `session`: the `go.mod`
    /// file of every module it requires, and below a module that was
    /// written for a Go older than 1.17 every file there is.
    pub(crate) fn read<F: Files>(session: &mut Session<'_, F>) -> Step<Self> {
        let mut roots: Vec<Release> = session
            .module
            .roots
            .iter()
            .map(|root| root.release.clone())
            .collect();
        roots.extend(session.module.go_roots());
        let mut reading = Reading {
            graph: Self::default(),
            read: HashMap::new(),
            pending: VecDeque::new(),
            queued: HashSet::new(),
        };
        for root in &roots {
            reading.select(root);
            reading.enqueue(root, false);
        }
        while let Some((release, is_deep)) = reading.pending.pop_front() {
            reading.read(session, &release, is_deep)?;
        }
        reading.graph.trouble = reading.first_trouble(&roots);
        let is_absent = |read: &Read| matches!(read, Err(Trouble::Download));
        reading.graph.downloads = reading.read.values().any(is_absent);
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

    /// Every module with the version that the build takes: Go's
    /// `BuildList` without the main module, in no order.
    pub(crate) fn build_list(&self) -> impl Iterator<Item = Release> {
        let selected = self.selected.iter();
        selected.map(|(path, version)| Release::new(path, version))
    }

    /// The version of the module `path` that the build takes: Go's
    /// `Selected`, or `None` where no `go.mod` file asks for the module.
    pub(crate) fn selected(&self, path: &str) -> Option<&str> {
        self.selected.get(path).map(|version| &**version)
    }
}
