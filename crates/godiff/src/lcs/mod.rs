//! Go's `internal/diff/lcs`: a longest common subsequence of two
//! sequences by Myers' algorithm, searched from both ends at once and
//! stopped after `LIMIT` steps from each, with the pieces found by then
//! put together as Go does. Step for step, because where it stops
//! decides which edits gopls answers.

mod runs;

use runs::{Diag, append, fix, prepend, sort, to_diffs};

/// How many steps the search takes from each end: Go's `maxDiffs / 2`.
const LIMIT: isize = 50;

/// What to replace: the items `start..end` of the first sequence give
/// way to `repl_start..repl_end` of the second. Go's `lcs.Diff`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Diff {
    /// Where the items that go start.
    pub start: usize,
    /// Where they end.
    pub end: usize,
    /// Where the items that come start in the second sequence.
    pub repl_start: usize,
    /// Where they end.
    pub repl_end: usize,
}

/// The edits that turn `a` into `b`: Go's `lcs.diff` with `twosided`.
pub fn diff<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Diff> {
    let (alen, blen) = (len(a), len(b));
    let mut graph = Graph {
        a,
        b,
        forward: Label::default(),
        backward: Label::default(),
        ux: alen,
        uy: blen,
        delta: alen - blen,
    };
    let lcs = graph.twosided();
    to_diffs(&lcs, alen, blen)
}

/// The length of `items` as a signed number.
fn len<T>(items: &[T]) -> isize {
    isize::try_from(items.len()).unwrap_or(isize::MAX)
}

/// `at` as a place in a sequence.
fn place(at: isize) -> usize {
    usize::try_from(at).unwrap_or(0)
}

/// Whether diagonal `k` can be reached in `d` steps.
const fn reach(d: isize, k: isize) -> bool {
    d >= 0 && -d <= k && k <= d
}

/// How far each diagonal got after each number of steps: Go's
/// triangular `label`.
#[derive(Default)]
struct Label {
    /// For each number of steps `d`, the place on diagonal `k` at
    /// `(d + k) / 2`.
    rows: Vec<Vec<isize>>,
}

impl Label {
    /// Notes that diagonal `k` got to `x` in `d` steps.
    fn set(&mut self, d: isize, k: isize, x: isize) {
        let row = place(d);
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Vec::new);
        }
        if let Some(cells) = self.rows.get_mut(row) {
            if cells.is_empty() {
                cells.resize(row + 1, 0);
            }
            if let Some(cell) = cells.get_mut(place(isize::midpoint(d, k))) {
                *cell = x;
            }
        }
    }

    /// How far diagonal `k` got in `d` steps.
    fn get(&self, d: isize, k: isize) -> isize {
        let cells = self.rows.get(place(d));
        let cell = cells.and_then(|cells| cells.get(place(isize::midpoint(d, k))));
        cell.copied().unwrap_or(0)
    }
}

/// The edit graph of two sequences: Go's `editGraph`, whose lower
/// corner is always the origin here.
struct Graph<'a, T> {
    /// The first sequence.
    a: &'a [T],
    /// The second.
    b: &'a [T],
    /// The search from the start.
    forward: Label,
    /// The search from the end.
    backward: Label,
    /// Where the first sequence ends, for now.
    ux: isize,
    /// Where the second ends, for now.
    uy: isize,
    /// The difference of the two lengths.
    delta: isize,
}

impl<T: PartialEq> Graph<'_, T> {
    /// How many items from `x` and `y` on are equal, up to the ends.
    fn common_prefix(&self, x: isize, y: isize) -> isize {
        let a = self.a.get(place(x)..place(self.ux)).unwrap_or_default();
        let b = self.b.get(place(y)..place(self.uy)).unwrap_or_default();
        let same = a.iter().zip(b).take_while(|(one, other)| one == other);
        isize::try_from(same.count()).unwrap_or(0)
    }

    /// How many items before `x` and `y` are equal.
    fn common_suffix(&self, x: isize, y: isize) -> isize {
        let a = self.a.get(..place(x)).unwrap_or_default();
        let b = self.b.get(..place(y)).unwrap_or_default();
        let same = a.iter().rev().zip(b.iter().rev());
        let same = same.take_while(|(one, other)| one == other);
        isize::try_from(same.count()).unwrap_or(0)
    }

    /// Where diagonal `k` gets from `x` along equal items.
    fn look_forward(&self, k: isize, x: isize) -> isize {
        let y = x - k;
        if x < self.ux && y < self.uy {
            x + self.common_prefix(x, y)
        } else {
            x
        }
    }

    /// Notes where diagonal `k` gets in `d` steps from `x`.
    fn set_forward(&mut self, d: isize, k: isize, x: isize) {
        let x = self.look_forward(k, x);
        self.forward.set(d, k, x);
    }

    /// Where the search back gets on diagonal `k` from `x`.
    fn look_backward(&self, k: isize, x: isize) -> isize {
        let y = x - (k + self.delta);
        if x > 0 && y > 0 {
            x - self.common_suffix(x, y)
        } else {
            x
        }
    }

    /// Notes where the search back gets on diagonal `k` in `d` steps
    /// from `x`.
    fn set_backward(&mut self, d: isize, k: isize, x: isize) {
        let x = self.look_backward(k, x);
        self.backward.set(d, k, x);
    }

    /// One more step from the start: the `d + 1`st.
    fn step_forward(&mut self, d: isize) {
        let low = self.forward.get(d, -d);
        self.set_forward(d + 1, -(d + 1), low);
        let high = self.forward.get(d, d) + 1;
        self.set_forward(d + 1, d + 1, high);
        for k in (-d + 1..d).step_by(2) {
            self.forward_cell(d, k);
        }
    }

    /// Step `d + 1` from the start on an inner diagonal `k`: the
    /// farther of the moves from its two neighbours, then down the
    /// equal items.
    fn forward_cell(&mut self, d: isize, k: isize) {
        let down = self.look_forward(k, self.forward.get(d, k - 1) + 1);
        let right = self.look_forward(k, self.forward.get(d, k + 1));
        self.forward.set(d + 1, k, down.max(right));
    }

    /// One more step from the end: the `d + 1`st.
    fn step_backward(&mut self, d: isize) {
        let low = self.backward.get(d, -d) - 1;
        self.set_backward(d + 1, -(d + 1), low);
        let high = self.backward.get(d, d);
        self.set_backward(d + 1, d + 1, high);
        for k in (-d + 1..d).step_by(2) {
            let up = self.look_backward(k, self.backward.get(d, k - 1));
            let left = self.look_backward(k, self.backward.get(d, k + 1) - 1);
            self.backward.set(d + 1, k, up.min(left));
        }
    }

    /// The runs on the way from the start to diagonal `k` after `d`
    /// steps: Go's `forwardlcs`.
    fn forward_lcs(&self, mut d: isize, mut k: isize) -> Vec<Diag> {
        let mut lcs = Vec::new();
        let mut x = self.forward.get(d, k);
        while x != 0 || x - k != 0 {
            if reach(d - 1, k - 1) && x - 1 == self.forward.get(d - 1, k - 1) {
                (d, k, x) = (d - 1, k - 1, x - 1);
                continue;
            }
            if reach(d - 1, k + 1) && x == self.forward.get(d - 1, k + 1) {
                (d, k) = (d - 1, k + 1);
                continue;
            }
            prepend(&mut lcs, x - 1, x - k - 1);
            x -= 1;
        }
        lcs
    }

    /// The runs on the way from the end to diagonal `k` after `d` steps
    /// back: Go's `backwardlcs`.
    fn backward_lcs(&self, mut d: isize, mut k: isize) -> Vec<Diag> {
        let mut lcs = Vec::new();
        let mut x = self.backward.get(d, k);
        while x != self.ux || x - (k + self.delta) != self.uy {
            if reach(d - 1, k - 1) && x == self.backward.get(d - 1, k - 1) {
                (d, k) = (d - 1, k - 1);
                continue;
            }
            if reach(d - 1, k + 1) && x + 1 == self.backward.get(d - 1, k + 1) {
                (d, k, x) = (d - 1, k + 1, x + 1);
                continue;
            }
            append(&mut lcs, x, x - (k + self.delta));
            x += 1;
        }
        lcs
    }

    /// Whether the search from the start reached the end in `d` steps on
    /// diagonal `k`.
    fn forward_done(&self, d: isize, k: isize) -> bool {
        let x = self.forward.get(d, k);
        x == self.ux && x - k == self.uy
    }

    /// The common subsequence by the search from the start alone: Go's
    /// `forward`, for the rest of the way after the two searches met.
    fn forward(&mut self) -> Vec<Diag> {
        self.set_forward(0, 0, 0);
        if self.forward_done(0, 0) {
            return self.forward_lcs(0, 0);
        }
        for d in 0..LIMIT {
            let low = self.forward.get(d, -d);
            self.set_forward(d + 1, -(d + 1), low);
            if self.forward_done(d + 1, -(d + 1)) {
                return self.forward_lcs(d + 1, -(d + 1));
            }
            let high = self.forward.get(d, d) + 1;
            self.set_forward(d + 1, d + 1, high);
            if self.forward_done(d + 1, d + 1) {
                return self.forward_lcs(d + 1, d + 1);
            }
            if let Some(k) = self.forward_inner(d) {
                return self.forward_lcs(d + 1, k);
            }
        }
        self.forward_lcs(LIMIT, self.forward_best())
    }

    /// Takes step `d + 1` on the diagonals strictly between the two
    /// outer ones, and answers the first that reaches the end.
    fn forward_inner(&mut self, d: isize) -> Option<isize> {
        for k in (-d + 1..d).step_by(2) {
            self.forward_cell(d, k);
            if self.forward_done(d + 1, k) {
                return Some(k);
            }
        }
        None
    }

    /// The diagonal on which the search from the start got farthest.
    fn forward_best(&self) -> isize {
        let (mut best, mut farthest) = (-LIMIT - 1, -1);
        for k in (-LIMIT..=LIMIT).step_by(2) {
            let x = self.forward.get(LIMIT, k);
            let y = x - k;
            if x + y > farthest && x <= self.ux && y <= self.uy {
                (farthest, best) = (x + y, k);
            }
        }
        best
    }

    /// The diagonal on which the search from the end got farthest.
    fn backward_best(&self) -> isize {
        let (mut best, mut nearest) = (-LIMIT - 1, 1 << 25);
        for k in (-LIMIT..=LIMIT).step_by(2) {
            let x = self.backward.get(LIMIT, k);
            let y = x - (k + self.delta);
            if x + y < nearest && x >= 0 && y >= 0 {
                (nearest, best) = (x + y, k);
            }
        }
        best
    }

    /// The common subsequence: Go's `twosided`.
    fn twosided(&mut self) -> Vec<Diag> {
        self.set_forward(0, 0, 0);
        let end = self.ux;
        self.set_backward(0, 0, end);
        for d in 0..LIMIT {
            if let Some(k) = self.two_done(d, d) {
                return self.two_lcs(d, d, k);
            }
            self.step_forward(d);
            if let Some(k) = self.two_done(d + 1, d) {
                return self.two_lcs(d + 1, d, k);
            }
            self.step_backward(d);
        }
        // Go panics where a search found no way, which cannot happen:
        // the edits then replace everything.
        let forward = self.forward_best();
        if forward < -LIMIT {
            return Vec::new();
        }
        let mut lcs = self.forward_lcs(LIMIT, forward);
        let backward = self.backward_best();
        if backward < -LIMIT {
            return Vec::new();
        }
        lcs.extend(self.backward_lcs(LIMIT, backward));
        fix(lcs)
    }

    /// The diagonal on which the search from the start after `df` steps
    /// meets the one from the end after `db`: Go's `twoDone`.
    fn two_done(&self, df: isize, db: isize) -> Option<isize> {
        if (df + db + self.delta) % 2 != 0 {
            return None;
        }
        let low = (-df).max(-db + self.delta);
        let high = df.min(db + self.delta);
        for k in (low..=high).step_by(2) {
            let x = self.forward.get(df, k);
            let u = self.backward.get(db, k - self.delta);
            if u > x {
                continue;
            }
            return Some(self.two_meet(df, db, k, high));
        }
        None
    }

    /// From the first diagonal `crossed` where the searches crossed, the first
    /// up to `high` where they touch or reach an edge, else `crossed`.
    fn two_meet(&self, df: isize, db: isize, crossed: isize, high: isize) -> isize {
        for diagonal in (crossed..=high).step_by(2) {
            let x = self.forward.get(df, diagonal);
            let y = x - diagonal;
            let u = self.backward.get(db, diagonal - self.delta);
            let v = u - diagonal;
            if x == u || u == 0 || v == 0 || y == self.uy || x == self.ux {
                return diagonal;
            }
        }
        crossed
    }

    /// The common subsequence through the place where the two searches
    /// met on diagonal `kf`: Go's `twolcs`.
    fn two_lcs(&mut self, df: isize, db: isize, kf: isize) -> Vec<Diag> {
        let x = self.forward.get(df, kf);
        let y = x - kf;
        let kb = kf - self.delta;
        let u = self.backward.get(db, kb);
        let v = u - kf;
        let joined = |mut lcs: Vec<Diag>, more: Vec<Diag>| {
            lcs.extend(more);
            sort(&mut lcs);
            lcs
        };
        if x == u {
            return joined(self.forward_lcs(df, kf), self.backward_lcs(db, kb));
        }
        if u > 0 && reach(df - 1, u - 1 - v) && self.forward.get(df - 1, u - 1 - v) == u - 1 {
            return joined(
                self.forward_lcs(df - 1, u - 1 - v),
                self.backward_lcs(db, kb),
            );
        }
        if v > 0 && reach(df - 1, u - (v - 1)) && self.forward.get(df - 1, u - (v - 1)) == u {
            return joined(
                self.forward_lcs(df - 1, u - (v - 1)),
                self.backward_lcs(db, kb),
            );
        }
        if u == 0 || v == 0 {
            return self.backward_lcs(db, kb);
        }
        if x == self.ux || y == self.uy {
            return self.forward_lcs(df, kf);
        }
        let right = x + 1 - y - self.delta;
        if x < self.ux && reach(db - 1, right) && self.backward.get(db - 1, right) == x + 1 {
            return joined(self.backward_lcs(db - 1, kb + 1), self.forward_lcs(df, kf));
        }
        let up = x - (y + 1) - self.delta;
        if y < self.uy && reach(db - 1, up) && self.backward.get(db - 1, up) == x {
            return joined(self.backward_lcs(db - 1, kb - 1), self.forward_lcs(df, kf));
        }
        let lcs = self.backward_lcs(db, kb);
        let (ux, uy) = (self.ux, self.uy);
        (self.ux, self.uy) = (u, v);
        let rest = self.forward();
        (self.ux, self.uy) = (ux, uy);
        joined(lcs, rest)
    }
}
