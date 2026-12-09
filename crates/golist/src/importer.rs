//! Which main module imports a package: Go's `buildStacks`, the
//! shortest chain of imports from the command line to each package.
//!
//! The `go` command names that module in its error for a package that
//! no module has, so that the user knows where to add one.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use super::package::Owner;
use super::resolve::Graph;

/// A node of Go's walk: a package, or the tests of one.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Node<'g> {
    /// The import path of the package.
    path: &'g str,
    /// Whether the node is the tests of the package.
    is_test: bool,
}

/// A node that the walk came to.
struct Reached<'g> {
    /// The node.
    node: Node<'g>,
    /// The place of the node it was first reached from, or `None` for
    /// a package of the command line.
    from: Option<usize>,
}

/// The chains of imports that Go's walk finds first.
pub struct Chains<'g> {
    /// What the module loader found.
    graph: &'g Graph,
    /// The nodes in the order the walk comes to them.
    order: Vec<Reached<'g>>,
    /// The place of each node.
    places: HashMap<Node<'g>, usize>,
}

impl<'g> Chains<'g> {
    /// Walks `graph` from the packages of the command line, `roots`,
    /// level by level: the imports of a package in their order, then its
    /// tests, which import what the test files do.
    pub(crate) fn walk(graph: &'g Graph, roots: &'g [Box<str>]) -> Self {
        let mut chains = Self {
            graph,
            order: Vec::new(),
            places: HashMap::new(),
        };
        for path in roots {
            chains.reach(path, false, None);
        }
        let mut at = 0;
        while let Some(node) = chains.order.get(at).map(|reached| reached.node) {
            let edges = graph.edges(node.path);
            let (imports, test_imports) = edges.map_or((&[][..], &[][..]), |edges| {
                (&*edges.imports, &*edges.test_imports)
            });
            for path in if node.is_test { test_imports } else { imports } {
                chains.reach(path, false, Some(at));
            }
            if !node.is_test && !test_imports.is_empty() {
                chains.reach(node.path, true, Some(at));
            }
            at = at.saturating_add(1);
        }
        chains
    }

    /// Adds the package `path`, or with `is_test` its tests, reached
    /// from the node at `from`, unless the walk has been there.
    fn reach(&mut self, path: &'g str, is_test: bool, from: Option<usize>) {
        let node = Node { path, is_test };
        if let Entry::Vacant(slot) = self.places.entry(node) {
            slot.insert(self.order.len());
            self.order.push(Reached { node, from });
        }
    }

    /// The place of the main module that needs the package `path`: the
    /// module of the nearest package on its chain that is in one. The
    /// package itself does not count, and a package of the command line
    /// has no chain.
    pub(crate) fn importer(&self, path: &str) -> Option<usize> {
        let is_test = false;
        let mut at = *self.places.get(&Node { path, is_test })?;
        loop {
            at = self.order.get(at)?.from?;
            let above = self.order.get(at)?.node.path;
            if let Owner::Main(place) = self.graph.owner(above) {
                return Some(place);
            }
        }
    }
}
