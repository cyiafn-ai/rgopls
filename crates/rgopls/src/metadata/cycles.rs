//! Rings of imports among the packages of a graph. The `go` command
//! lists none, but two loads can come to one between them, and the
//! type checker must never meet it. gopls's `breakImportCycles`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gotypes::BuildMix;

use super::names::Id;
use super::package::Package;
use crate::load::Problem;

/// The packages of a graph while some come into it: those it has,
/// and behind them those that come.
pub(super) struct Nodes<'a> {
    pub(super) kept: &'a [Arc<Package>],
    pub(super) come: &'a [Package],
}

impl Nodes<'_> {
    /// The package at `at`.
    fn package(&self, at: usize) -> Option<&Package> {
        let come = at.checked_sub(self.kept.len());
        come.map_or_else(
            || self.kept.get(at).map(|package| &**package),
            |at| self.come.get(at),
        )
    }

    /// How many packages there are.
    const fn len(&self) -> usize {
        self.kept.len() + self.come.len()
    }
}

/// A package the search is in, with how many of its imports are
/// followed.
struct Open {
    at: usize,
    followed: usize,
}

/// What the search knows of one package.
#[derive(Clone, Copy, Default)]
struct Mark {
    /// When the package was first met, from 1 on, and 0 before.
    met: usize,
    /// The earliest package that can be reached from it.
    low: usize,
    /// Whether it is met and in no finished part yet.
    is_waiting: bool,
}

/// One import of a package the search is in.
enum Step {
    /// It leads to the package at this place.
    To(usize),
    /// It leads to no package of the graph.
    Nowhere,
    /// The package has no more imports.
    Done,
}

/// The search for packages that import each other in a ring: the
/// strongly connected parts of the graph, by Tarjan's algorithm,
/// without recursion because a chain of imports can be long.
struct Search<'a> {
    nodes: &'a Nodes<'a>,
    /// Where each ID stands.
    places: HashMap<&'a str, usize, BuildMix>,
    marks: Vec<Mark>,
    /// The packages that are met and in no finished part yet.
    waiting: Vec<usize>,
    count: usize,
    /// The parts with more than one package.
    rings: Vec<Vec<usize>>,
}

impl Search<'_> {
    /// Import number `number` of the package at `at`.
    fn import(&self, at: usize, number: usize) -> Step {
        let imports = self
            .nodes
            .package(at)
            .map(|package| &package.deps_by_pkg_path);
        let Some((_, id)) = imports.and_then(|imports| imports.get(number)) else {
            return Step::Done;
        };
        self.places
            .get(id.as_str())
            .map_or(Step::Nowhere, |&to| Step::To(to))
    }

    /// What is known of the package at `at`.
    fn mark(&self, at: usize) -> Mark {
        self.marks.get(at).copied().unwrap_or_default()
    }

    /// Notes that the package at `at` reaches one met at `met`.
    fn reach(&mut self, at: usize, met: usize) {
        if let Some(mark) = self.marks.get_mut(at) {
            mark.low = mark.low.min(met);
        }
    }

    /// Meets the package at `at`.
    fn meet(&mut self, at: usize, open: &mut Vec<Open>) {
        self.count += 1;
        if let Some(mark) = self.marks.get_mut(at) {
            *mark = Mark {
                met: self.count,
                low: self.count,
                is_waiting: true,
            };
        }
        self.waiting.push(at);
        open.push(Open { at, followed: 0 });
    }

    /// Follows an import of the package at `at` to the one at `to`.
    fn follow(&mut self, at: usize, to: usize, open: &mut Vec<Open>) {
        let mark = self.mark(to);
        if mark.met == 0 {
            self.meet(to, open);
        } else if mark.is_waiting {
            self.reach(at, mark.met);
        }
    }

    /// Leaves the package at `at`, all of whose imports are followed:
    /// if nothing it reaches was met before it, it and what waits
    /// since it was met are a part. The package that imports it
    /// reaches what it reaches.
    fn leave(&mut self, at: usize, open: &[Open]) {
        let mark = self.mark(at);
        if let Some(parent) = open.last() {
            self.reach(parent.at, mark.low);
        }
        if mark.low != mark.met {
            return;
        }
        let mut part = Vec::new();
        while let Some(member) = self.waiting.pop() {
            if let Some(mark) = self.marks.get_mut(member) {
                mark.is_waiting = false;
            }
            part.push(member);
            if member == at {
                break;
            }
        }
        if part.len() > 1 {
            self.rings.push(part);
        }
    }

    /// Searches from the package at `start`.
    fn from(&mut self, start: usize) {
        let mut open = Vec::new();
        self.meet(start, &mut open);
        while let Some(top) = open.last_mut() {
            let (at, number) = (top.at, top.followed);
            top.followed += 1;
            match self.import(at, number) {
                Step::To(to) => self.follow(at, to, &mut open),
                Step::Nowhere => {}
                Step::Done => {
                    open.pop();
                    self.leave(at, &open);
                }
            }
        }
    }
}

/// The rings among `nodes` that a package that comes is in, each as
/// the places of its packages. The graph before had no ring, so every
/// ring has such a package.
fn rings(nodes: &Nodes<'_>) -> Vec<Vec<usize>> {
    let ids = (0..nodes.len()).filter_map(|at| Some((nodes.package(at)?.id.as_str(), at)));
    let mut search = Search {
        nodes,
        places: ids.collect(),
        marks: vec![Mark::default(); nodes.len()],
        waiting: Vec::new(),
        count: 0,
        rings: Vec::new(),
    };
    for at in nodes.kept.len()..nodes.len() {
        if search.mark(at).met == 0 {
            search.from(at);
        }
    }
    search.rings
}

/// Takes the imports away that close a ring among the packages of
/// `kept` and `come`, where two packages have one ID the one of
/// `come` alone. Only a package that comes can lose an import: it
/// loses those of every package of its ring, and gets an error if it
/// has none, because whatever is wrong with a package may be a ring
/// when the package is next looked at.
pub(super) fn break_rings(kept: &[Arc<Package>], come: &mut [Package]) {
    let found = rings(&Nodes { kept, come });
    for ring in found {
        let nodes = Nodes { kept, come };
        let members = ring
            .iter()
            .filter_map(|&at| Some(nodes.package(at)?.id.clone()));
        let members: HashSet<Id> = members.collect();
        for at in ring.iter().filter_map(|at| at.checked_sub(kept.len())) {
            let Some(package) = come.get_mut(at) else {
                continue;
            };
            let inside = |id: &Id| members.contains(id);
            package
                .deps_by_imp_path
                .retain(|import| !import.to.as_ref().is_some_and(inside));
            package.deps_by_pkg_path.retain(|(_, id)| !inside(id));
            if package.errors.is_empty() {
                package.errors.push(Problem {
                    pos: String::new(),
                    msg: "detected import cycle".to_owned(),
                });
            }
        }
    }
}
