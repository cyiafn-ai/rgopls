//! The order in which the package's values are computed, and the
//! cycles among them: Go's `initorder.go`.
//!
//! Only variables have an order that Go keeps. Constants are in the
//! graph because a constant that refers to itself is reported here.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::checker::Checker;
use crate::code::Code;
use crate::report::{at_obj, error, report};

/// A declaration that waits in the queue: how many declarations it
/// still waits for, then its place in the source, least first.
type Waiting = Reverse<(u32, u32)>;

/// The declarations and what each depends on: Go's dependency graph.
struct Graph {
    /// For each declaration, the ones its value refers to, sorted.
    succ: Vec<Vec<u32>>,
    /// For each declaration, the ones whose values refer to it.
    pred: Vec<Vec<u32>>,
}

impl Graph {
    /// The declarations that `from` refers to.
    fn after(&self, from: usize) -> &[u32] {
        self.succ.get(from).map_or(&[], Vec::as_slice)
    }

    /// A way from `from` to `to` along the references, as the
    /// declarations on it from the last to the first: Go's `findPath`.
    ///
    /// The search goes as deep as the longest chain of references, so
    /// it keeps its own stack of the references still to follow.
    fn find_path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut seen = vec![false; self.succ.len()];
        let mut trail: Vec<(usize, usize)> = vec![(from, 0)];
        while let Some(top) = trail.last_mut() {
            let (at, next) = *top;
            top.1 += 1;
            let Some(&dep) = self.after(at).get(next) else {
                trail.pop();
                continue;
            };
            let dep = usize::try_from(dep).ok()?;
            if dep == to {
                let mut path = vec![dep];
                path.extend(trail.iter().skip(1).rev().map(|&(at, _)| at));
                return Some(path);
            }
            if !std::mem::replace(seen.get_mut(dep)?, true) {
                trail.push((dep, 0));
            }
        }
        None
    }
}

/// The graph of the declarations.
fn graph(check: &mut Checker<'_>) -> Graph {
    let mut pred = vec![Vec::new(); check.decls.len()];
    let mut succ = Vec::with_capacity(check.decls.len());
    for (from, decl) in check.decls.iter_mut().enumerate() {
        let mut deps = std::mem::take(&mut decl.deps);
        deps.sort_unstable();
        deps.dedup();
        let from = u32::try_from(from).unwrap_or(u32::MAX);
        for &to in &deps {
            let to = usize::try_from(to).unwrap_or(usize::MAX);
            if let Some(pred) = pred.get_mut(to) {
                pred.push(from);
            }
        }
        succ.push(deps);
    }
    Graph { succ, pred }
}

/// Reports the values that refer to themselves: Go's `initOrder`.
///
/// Go takes the declarations one by one, each time the one with
/// the fewest references to declarations not yet taken, and the
/// earlier one of two. One that still has such a reference when it
/// is taken is on a cycle.
pub fn init_order(check: &mut Checker<'_>) {
    if check.decls.iter().all(|decl| decl.deps.is_empty()) {
        return;
    }
    let graph = graph(check);
    let mut waits: Vec<u32> = graph
        .succ
        .iter()
        .map(|deps| u32::try_from(deps.len()).unwrap_or(u32::MAX))
        .collect();
    let order = |decl: usize| u32::try_from(decl).unwrap_or(u32::MAX);
    let mut queue: BinaryHeap<Waiting> = waits
        .iter()
        .enumerate()
        .map(|(decl, &wait)| Reverse((wait, order(decl))))
        .collect();
    let mut taken = vec![false; waits.len()];
    while let Some(Reverse((wait, decl))) = queue.pop() {
        let at = usize::try_from(decl).unwrap_or(usize::MAX);
        // An entry that is out of date was replaced by a newer one.
        if taken.get(at) != Some(&false) || waits.get(at) != Some(&wait) {
            continue;
        }
        if let Some(taken) = taken.get_mut(at) {
            *taken = true;
        }
        if wait > 0
            && let Some(cycle) = graph.find_path(at, at)
        {
            report_cycle(check, &cycle);
        }
        for &pred in graph.pred.get(at).map_or(&[][..], Vec::as_slice) {
            let Some(wait) = waits.get_mut(usize::try_from(pred).unwrap_or(usize::MAX)) else {
                continue;
            };
            *wait = wait.saturating_sub(1);
            queue.push(Reverse((*wait, pred)));
        }
    }
}

/// Reports the cycle of the declarations `cycle`, which is in the
/// order of [`Graph::find_path`]: Go's `reportCycle`.
fn report_cycle(check: &mut Checker<'_>, cycle: &[usize]) {
    let object = |at: &usize| check.decls.get(*at).map(|decl| decl.obj);
    let Some(first) = cycle.first().and_then(object) else {
        return;
    };
    let at = at_obj(check, first);
    let name = check.name_of(first).to_owned();
    if cycle.len() == 1 {
        let msg = format!("initialization cycle: {name} refers to itself");
        error(check, at, Code::InvalidInitCycle, msg);
        return;
    }
    let mut parts = vec![(at, format!("initialization cycle for {name}"))];
    let mut from = first;
    for next in cycle.iter().rev().filter_map(object) {
        let msg = format!("{} refers to {}", check.name_of(from), check.name_of(next));
        parts.push((at_obj(check, from), msg));
        from = next;
    }
    report(check, Code::InvalidInitCycle, false, &parts);
}
