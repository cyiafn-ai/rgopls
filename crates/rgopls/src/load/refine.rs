//! The packages of a load as a graph: go/packages' `refine` in the
//! mode gopls loads with, which makes the imports of every package
//! that can be reached from one that was asked for.

use std::collections::HashMap;

use gotypes::Sizes;

use super::contains::Found;
use super::package::Package;
use super::response::Node;

/// An import of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The import path, as the source spells it.
    pub path: String,
    /// The place of the package among the packages of the load.
    pub to: usize,
}

/// What `packages.Load` gives gopls.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// Every package that the `go` command listed.
    pub packages: Vec<Package>,
    /// For each package, in step with `packages`, what it imports, in
    /// the order of the paths. A package that cannot be reached from
    /// one that was asked for has none.
    pub imports: Vec<Vec<Import>>,
    /// The places of the packages that were asked for.
    pub roots: Vec<usize>,
    /// The sizes of types for the compiler and the processor of the
    /// `go` command.
    pub sizes: Sizes,
}

/// How far the walk has come with a package.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Colour {
    /// Not reached.
    White,
    /// Under way: what it imports is being walked.
    Grey,
    /// Done.
    Black,
}

/// The walk over the packages, depth first.
struct Walk<'f> {
    nodes: &'f [Node],
    /// Where the package of an ID stands.
    places: HashMap<&'f str, usize>,
    colours: Vec<Colour>,
    imports: Vec<Vec<Import>>,
    /// The packages under way, each with how many of its imports are
    /// walked.
    stack: Vec<(usize, usize)>,
}

impl Walk<'_> {
    /// Says how far the package at `at` is.
    fn paint(&mut self, at: usize, colour: Colour) {
        if let Some(place) = self.colours.get_mut(at) {
            *place = colour;
        }
    }

    /// Starts on the package at `at`, if it is not reached yet.
    fn enter(&mut self, at: usize) {
        if self.colours.get(at) == Some(&Colour::White) {
            self.paint(at, Colour::Grey);
            self.stack.push((at, 0));
        }
    }

    /// Walks the next import of the package that is under way, or
    /// leaves the package when it has no more. Says whether a package
    /// was under way.
    fn step(&mut self) -> bool {
        let Some((at, next)) = self.stack.last_mut() else {
            return false;
        };
        let at = *at;
        let edge = self.nodes.get(at).and_then(|node| node.imports.get(*next));
        let Some((path, id)) = edge else {
            self.paint(at, Colour::Black);
            self.stack.pop();
            return true;
        };
        *next += 1;
        let Some(&to) = self.places.get(id.as_str()) else {
            return true;
        };
        // An import that leads back to a package under way goes.
        if self.colours.get(to) == Some(&Colour::Grey) {
            return true;
        }
        self.enter(to);
        if let Some(kept) = self.imports.get_mut(at) {
            let path = path.clone();
            kept.push(Import { path, to });
        }
        true
    }
}

/// Makes the graph of `found`.
///
/// The packages are walked from those that were asked for, depth
/// first. An import of a package that is not listed is left out, and
/// so is one that leads back to a package whose imports are being
/// walked: the graph has no cycle. Go walks the imports of a package
/// in the order of a map, so which import of a cycle goes can differ
/// from run to run there. Here they are walked in the order of their
/// paths.
pub fn refine(found: Found, sizes: Sizes) -> Loaded {
    let nodes = found.packages.as_slice();
    let ids = nodes.iter().map(|node| node.package.id.as_str());
    let mut walk = Walk {
        nodes,
        places: ids.zip(0..).collect(),
        colours: vec![Colour::White; nodes.len()],
        imports: vec![Vec::new(); nodes.len()],
        stack: Vec::new(),
    };
    let place = |id: &String| walk.places.get(id.as_str()).copied();
    let roots: Vec<usize> = found.roots.iter().filter_map(place).collect();
    for &root in &roots {
        walk.enter(root);
        while walk.step() {}
    }
    let imports = walk.imports;
    let packages = found.packages.into_iter().map(|node| node.package);
    Loaded {
        packages: packages.collect(),
        imports,
        roots,
        sizes,
    }
}
