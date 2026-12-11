//! The runs of equal items that the search finds, and how Go turns
//! them into edits: `lcs.go`'s helpers of `internal/diff/lcs`.

use super::{Diff, place};

/// A run of `len` equal items at `x` in the first sequence and `y` in
/// the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Diag {
    /// Where the run starts in the first sequence.
    pub(super) x: isize,
    /// Where it starts in the second.
    pub(super) y: isize,
    /// How long it is.
    pub(super) len: isize,
}

/// Where a run lies against one that is kept: Go's `direction`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// Nothing is left of it.
    Empty,
    /// Below and to the left, or above and to the right.
    Apart,
    /// Across it.
    Bad,
}

/// The edits between the runs of `lcs`: Go's `lcs.toDiffs`.
pub(super) fn to_diffs(lcs: &[Diag], alen: isize, blen: isize) -> Vec<Diff> {
    let mut diffs = Vec::new();
    let (mut pa, mut pb) = (0, 0);
    let mut push = |start: isize, end: isize, repl_start: isize, repl_end: isize| {
        diffs.push(Diff {
            start: place(start),
            end: place(end),
            repl_start: place(repl_start),
            repl_end: place(repl_end),
        });
    };
    for run in lcs {
        if pa < run.x || pb < run.y {
            push(pa, run.x, pb, run.y);
        }
        pa = run.x + run.len;
        pb = run.y + run.len;
    }
    if pa < alen || pb < blen {
        push(pa, alen, pb, blen);
    }
    diffs
}

/// Sorts runs by where they start in the first sequence, the longer
/// first: Go's `lcs.sort`, with Go's unstable sort.
pub(super) fn sort(lcs: &mut [Diag]) {
    gosort::sort_by(lcs, |one, other| {
        if one.x == other.x {
            one.len > other.len
        } else {
            one.x < other.x
        }
    });
}

/// Adds the item pair `x`, `y` in front of `lcs`, growing its first run
/// where the pair goes with it: Go's `lcs.prepend`.
pub(super) fn prepend(lcs: &mut Vec<Diag>, x: isize, y: isize) {
    if let Some(first) = lcs.first_mut()
        && first.x == x + 1
        && first.y == y + 1
    {
        first.x = x;
        first.y = y;
        first.len += 1;
        return;
    }
    lcs.insert(0, Diag { x, y, len: 1 });
}

/// Adds the item pair `x`, `y` behind `lcs`: Go's `lcs.append`.
pub(super) fn append(lcs: &mut Vec<Diag>, x: isize, y: isize) {
    if let Some(last) = lcs.last_mut()
        && last.x + last.len == x
        && last.y + last.len == y
    {
        last.len += 1;
        return;
    }
    lcs.push(Diag { x, y, len: 1 });
}

/// What is left of the run `prop` beside the run `exist`, and where:
/// Go's `overlap`.
const fn overlap(exist: Diag, mut prop: Diag) -> (Direction, Diag) {
    if prop.x <= exist.x && exist.x < prop.x + prop.len {
        prop.len -= prop.x + prop.len - exist.x;
        if prop.len <= 0 {
            return (Direction::Empty, prop);
        }
    }
    if exist.x <= prop.x && prop.x < exist.x + exist.len {
        let delta = exist.x + exist.len - prop.x;
        prop.len -= delta;
        if prop.len <= 0 {
            return (Direction::Empty, prop);
        }
        prop.x += delta;
        prop.y += delta;
    }
    if prop.y <= exist.y && exist.y < prop.y + prop.len {
        prop.len -= prop.y + prop.len - exist.y;
        if prop.len <= 0 {
            return (Direction::Empty, prop);
        }
    }
    if exist.y <= prop.y && prop.y < exist.y + exist.len {
        let delta = exist.y + exist.len - prop.y;
        prop.len -= delta;
        if prop.len <= 0 {
            return (Direction::Empty, prop);
        }
        prop.x += delta;
        prop.y += delta;
    }
    let below = prop.x + prop.len <= exist.x && prop.y + prop.len <= exist.y;
    let above = exist.x + exist.len <= prop.x && exist.y + exist.len <= prop.y;
    if below || above {
        (Direction::Apart, prop)
    } else {
        (Direction::Bad, prop)
    }
}

/// Runs found from both ends that may cross, made into a common
/// subsequence: the longest first, each cut where it meets one that is
/// kept, as Go's `lcs.fix` does.
pub(super) fn fix(mut lcs: Vec<Diag>) -> Vec<Diag> {
    gosort::sort_by(&mut lcs, |one, other| one.len > other.len);
    let mut kept: Vec<Diag> = Vec::with_capacity(lcs.len());
    let mut runs = lcs.into_iter();
    let Some(first) = runs.next() else {
        return kept;
    };
    kept.push(first);
    for run in runs {
        let mut direction = Direction::Empty;
        let mut next = run;
        for &exist in &kept {
            (direction, next) = overlap(exist, next);
            if direction != Direction::Apart {
                break;
            }
        }
        if next.len > 0 && direction != Direction::Bad {
            kept.push(next);
        }
    }
    sort(&mut kept);
    kept
}
