//! The order in which the package's values are computed, and the
//! cycles among them: Go's `initorder.go`.
//!
//! Only variables have an order that Go keeps. Constants are in the
//! graph because a constant that refers to itself is reported here.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use gosyntax::ast::ExprId;
use gotypes::ObjId;

use crate::checker::Checker;
use crate::code::Code;
use crate::declinfo::Decl;
use crate::report::{at_obj, error, report};

/// One step of the order: the variables that get the value `rhs` of
/// the file `file`. Go's `Initializer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Initializer<'a> {
    /// The variables: one, or several that share the value.
    pub lhs: &'a [ObjId],
    /// The file of the value, by its place among the files.
    pub file: usize,
    /// The value as written.
    pub rhs: ExprId,
}

/// A step as it is kept: where its variables end in the list of all.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// One past its last variable.
    end: u32,
    /// The file of the value.
    file: u32,
    /// The value.
    rhs: ExprId,
}

/// The order in which the variables of a package get their values:
/// Go's `Info.InitOrder`.
#[derive(Debug, Default)]
pub struct InitOrder {
    /// The variables of all steps, one step after the other.
    lhs: Vec<ObjId>,
    /// The steps.
    steps: Vec<Step>,
}

impl InitOrder {
    /// How many steps there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether no variable has a value.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The steps, first to last.
    pub fn iter(&self) -> impl Iterator<Item = Initializer<'_>> {
        let mut start = 0;
        self.steps.iter().map(move |step| {
            let end = usize::try_from(step.end).unwrap_or(usize::MAX);
            let lhs = self.lhs.get(start..end).unwrap_or_default();
            start = end;
            Initializer {
                lhs,
                file: usize::try_from(step.file).unwrap_or(usize::MAX),
                rhs: step.rhs,
            }
        })
    }

    /// Adds the step that gives the variables `lhs` the value `rhs`
    /// of the file `file`.
    fn push(&mut self, lhs: &[ObjId], file: usize, rhs: ExprId) {
        self.lhs.extend_from_slice(lhs);
        self.steps.push(Step {
            end: number(self.lhs.len()),
            file: number(file),
            rhs,
        });
    }
}

/// `at` as a number of 32 bits. A package has fewer declarations.
fn number(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// `at` as a place in a list.
fn place(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

/// A declaration that waits in the queue, least first: Go's
/// `nodeQueue.Less` as one number. The highest bit says that it is a
/// variable, the 31 bits below how many declarations it still waits
/// for, and the low half is its place in the source.
type Waiting = Reverse<u64>;

/// The bits of [`Waiting`] that hold the place in the source.
const PLACE: u64 = 0xffff_ffff;

/// The most declarations that [`Waiting`] can count.
const MOST: u32 = 0x7fff_ffff;

/// The entry of the queue for the declaration `at`, which waits for
/// `wait` others.
fn waiting(check: &Checker<'_>, at: u32, wait: u32) -> Waiting {
    let constant = check.decls.get(place(at)).is_some_and(Decl::is_const);
    let var = u64::from(!constant) << 63;
    Reverse(var | u64::from(wait.min(MOST)) << 32 | u64::from(at))
}

/// The declarations and what each depends on: Go's dependency graph.
struct Graph {
    /// For each declaration, the ones its value refers to, sorted.
    deps: Vec<Vec<u32>>,
    /// For each declaration that is no function, how many that are no
    /// functions it refers to, directly or through functions: Go's
    /// graph with the functions taken out, of which only the counts are
    /// read.
    waits: Vec<u32>,
    /// For each declaration, the ones whose values refer to it.
    pred: Vec<Vec<u32>>,
}

impl Graph {
    /// The declarations that `from` refers to.
    fn after(&self, from: usize) -> &[u32] {
        self.deps.get(from).map_or(&[], Vec::as_slice)
    }

    /// A way from `from` to `to` along the references, as the
    /// declarations on it from the last to the first: Go's `findPath`.
    ///
    /// The search goes as deep as the longest chain of references, so
    /// it keeps its own stack of the references still to follow.
    fn find_path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut seen = vec![false; self.deps.len()];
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

/// The declaration that keeps what the value of the declaration `at`
/// refers to: the first of its group, or itself.
fn keeper(check: &Checker<'_>, at: usize) -> usize {
    let group = check
        .decls
        .get(at)
        .and_then(|decl| Checker::group_of(decl.what));
    let group = group.and_then(|group| check.groups.get(group));
    group.and_then(|group| group.owner).unwrap_or(at)
}

/// The graph of the declarations. The variables of a group all refer
/// to what their one value refers to.
fn graph(check: &mut Checker<'_>) -> Graph {
    let mut deps: Vec<Vec<u32>> = Vec::with_capacity(check.decls.len());
    for from in 0..check.decls.len() {
        let keeper = keeper(check, from);
        let refs = if keeper == from {
            let found = check.decls.get_mut(from).map(|decl| &mut decl.deps);
            let mut refs = found.map_or_else(Vec::new, std::mem::take);
            refs.sort_unstable();
            refs.dedup();
            refs
        } else {
            deps.get(keeper).cloned().unwrap_or_default()
        };
        deps.push(refs);
    }
    let is_func = |at: u32| check.decls.get(place(at)).is_some_and(Decl::is_func);
    let mut pred = vec![Vec::new(); deps.len()];
    let mut waits = Vec::with_capacity(deps.len());
    let mut found = Vec::new();
    for (from, refs) in deps.iter().enumerate() {
        let succ: &[u32] = if is_func(number(from)) {
            &[]
        } else if refs.iter().any(|&to| is_func(to)) {
            through_funcs(&deps, &is_func, refs, &mut found);
            &found
        } else {
            refs
        };
        for &to in succ {
            if let Some(pred) = pred.get_mut(place(to)) {
                pred.push(number(from));
            }
        }
        waits.push(number(succ.len()));
    }
    Graph { deps, waits, pred }
}

/// Puts in `found` the declarations that are no functions that `refs`
/// refer to, directly or through functions, each once and sorted: the
/// edges that Go's `dependencyGraph` leaves when it takes the functions
/// out.
fn through_funcs(
    deps: &[Vec<u32>],
    is_func: &impl Fn(u32) -> bool,
    refs: &[u32],
    found: &mut Vec<u32>,
) {
    found.clear();
    let mut seen = Vec::new();
    let mut todo: Vec<u32> = refs.to_vec();
    while let Some(to) = todo.pop() {
        if !is_func(to) {
            found.push(to);
        } else if !seen.contains(&to) {
            seen.push(to);
            todo.extend(deps.get(place(to)).map_or(&[][..], Vec::as_slice));
        }
    }
    found.sort_unstable();
    found.dedup();
}

/// Finds the order of the values of the variables and reports the
/// values that refer to themselves: Go's `initOrder`.
///
/// Go takes the declarations one by one: constants before variables,
/// then the one with the fewest references to declarations not yet
/// taken, and the earlier one of two. One that still has such a
/// reference when it is taken is on a cycle.
pub fn init_order(check: &mut Checker<'_>) {
    if check.decls.iter().all(|decl| decl.deps.is_empty()) {
        // Nothing waits for anything, so the order is the one of the
        // source.
        for at in 0..check.decls.len() {
            emit(check, at);
        }
        return;
    }
    let mut graph = graph(check);
    let mut waits = std::mem::take(&mut graph.waits);
    let mut queue: BinaryHeap<Waiting> = waits
        .iter()
        .enumerate()
        .filter(|&(at, _)| !check.decls.get(at).is_some_and(Decl::is_func))
        .map(|(at, &wait)| waiting(check, number(at), wait))
        .collect();
    let mut taken = vec![false; waits.len()];
    while let Some(Reverse(entry)) = queue.pop() {
        let wait = (entry >> 32) & u64::from(MOST);
        let at = usize::try_from(entry & PLACE).unwrap_or(usize::MAX);
        // An entry that is out of date was replaced by a newer one.
        let now = waits.get(at).map(|&wait| u64::from(wait.min(MOST)));
        if taken.get(at) != Some(&false) || now != Some(wait) {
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
            let Some(wait) = waits.get_mut(place(pred)) else {
                continue;
            };
            *wait = wait.saturating_sub(1);
            queue.push(waiting(check, pred, *wait));
        }
        emit(check, at);
    }
}

/// Adds the value of the declaration `at` to the order if it declares
/// a variable, unless it has none or another variable of its group
/// added it: the end of the loop of Go's `initOrder`.
fn emit(check: &mut Checker<'_>, at: usize) {
    let Some(decl) = check.decls.get(at).filter(|decl| !decl.is_const()) else {
        return;
    };
    let (Some(init), obj, file) = (decl.init, decl.obj, decl.file) else {
        return;
    };
    let group = Checker::group_of(decl.what);
    let Some(group) = group.and_then(|group| check.groups.get_mut(group)) else {
        check.init_order.push(&[obj], file, init);
        return;
    };
    if !std::mem::replace(&mut group.emitted, true) {
        check.init_order.push(&group.lhs, file, init);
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
