//! Go's `slices.SortFunc`: a pattern-defeating quicksort.
//!
//! The order it leaves equal elements in is part of what gofmt prints:
//! `ast.SortImports` sorts import specs and their comments with it, and
//! two that compare equal can still differ. So this is Go's algorithm
//! step for step, not a sort of the standard library.

/// Sorts `data` as `slices.SortFunc` does with a function that is
/// negative exactly where `less` holds.
pub fn sort_by<T, F>(data: &mut [T], less: F)
where
    F: FnMut(&T, &T) -> bool,
{
    let len = data.len();
    let limit = len.bit_width();
    Sorter { data, less }.pdqsort(0, len, limit);
}

/// What `choosePivot` learns about a range on the way.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hint {
    Unknown,
    Increasing,
    Decreasing,
}

struct Sorter<'data, T, F> {
    data: &'data mut [T],
    less: F,
}

impl<T, F> Sorter<'_, T, F>
where
    F: FnMut(&T, &T) -> bool,
{
    /// Whether the element at `i` sorts before the one at `j`.
    fn lt(&mut self, i: usize, j: usize) -> bool {
        match (self.data.get(i), self.data.get(j)) {
            (Some(a), Some(b)) => (self.less)(a, b),
            _ => false,
        }
    }

    fn insertion_sort(&mut self, a: usize, b: usize) {
        for i in a + 1..b {
            let mut j = i;
            while j > a && self.lt(j, j - 1) {
                self.data.swap(j, j - 1);
                j -= 1;
            }
        }
    }

    fn sift_down(&mut self, lo: usize, hi: usize, first: usize) {
        let mut root = lo;
        loop {
            let mut child = 2 * root + 1;
            if child >= hi {
                return;
            }
            if child + 1 < hi && self.lt(first + child, first + child + 1) {
                child += 1;
            }
            if !self.lt(first + root, first + child) {
                return;
            }
            self.data.swap(first + root, first + child);
            root = child;
        }
    }

    fn heap_sort(&mut self, a: usize, b: usize) {
        let hi = b - a;
        for i in (0..=(hi - 1) / 2).rev() {
            self.sift_down(i, hi, a);
        }
        for i in (0..hi).rev() {
            self.data.swap(a, a + i);
            self.sift_down(0, i, a);
        }
    }

    /// Sorts the range from `a` to `b`. `limit` is how many bad pivots
    /// it takes before it falls back to a heap sort.
    fn pdqsort(&mut self, a: usize, b: usize, limit: u32) {
        const MAX_INSERTION: usize = 12;
        let (mut a, mut b, mut limit) = (a, b, limit);
        let (mut was_balanced, mut was_partitioned) = (true, true);
        loop {
            let length = b - a;
            if length <= MAX_INSERTION {
                self.insertion_sort(a, b);
                return;
            }
            if limit == 0 {
                self.heap_sort(a, b);
                return;
            }
            if !was_balanced {
                self.break_patterns(a, b);
                limit -= 1;
            }
            let Some(pivot) = self.pivot(a, b, was_balanced && was_partitioned) else {
                return;
            };
            // Elements equal to the one before the range go first: they
            // are the smallest in it.
            if a > 0 && !self.lt(a - 1, pivot) {
                a = self.partition_equal(a, b, pivot);
                continue;
            }
            let (mid, already_partitioned) = self.partition(a, b, pivot);
            was_partitioned = already_partitioned;
            let (left, right) = (mid - a, b - mid);
            if left < right {
                was_balanced = left >= length / 8;
                self.pdqsort(a, mid, limit);
                a = mid + 1;
            } else {
                was_balanced = right >= length / 8;
                self.pdqsort(mid + 1, b, limit);
                b = mid;
            }
        }
    }

    /// Chooses the pivot of a range, which it reverses when it looks
    /// decreasing. `None` when the range looked increasing and a few
    /// insertions, tried when `sorted_before` says so, sorted it.
    fn pivot(&mut self, a: usize, b: usize, sorted_before: bool) -> Option<usize> {
        let (mut pivot, mut hint) = self.choose_pivot(a, b);
        if hint == Hint::Decreasing {
            self.data.get_mut(a..b).unwrap_or_default().reverse();
            pivot = (b - 1) - (pivot - a);
            hint = Hint::Increasing;
        }
        let sorted = sorted_before && hint == Hint::Increasing && self.partial_insertion_sort(a, b);
        (!sorted).then_some(pivot)
    }

    /// Moves the elements before the pivot to the left and returns where
    /// the pivot is then, and whether nothing had to move.
    fn partition(&mut self, a: usize, b: usize, pivot: usize) -> (usize, bool) {
        self.data.swap(a, pivot);
        let (mut i, mut j) = (a + 1, b - 1);
        let mut swapped = false;
        loop {
            while i <= j && self.lt(i, a) {
                i += 1;
            }
            while i <= j && !self.lt(j, a) {
                j -= 1;
            }
            if i > j {
                break;
            }
            self.data.swap(i, j);
            swapped = true;
            i += 1;
            j -= 1;
        }
        self.data.swap(j, a);
        (j, !swapped)
    }

    /// Moves the elements equal to the pivot to the left and returns
    /// where the larger ones start.
    fn partition_equal(&mut self, a: usize, b: usize, pivot: usize) -> usize {
        self.data.swap(a, pivot);
        let (mut i, mut j) = (a + 1, b - 1);
        loop {
            while i <= j && !self.lt(a, i) {
                i += 1;
            }
            while i <= j && self.lt(a, j) {
                j -= 1;
            }
            if i > j {
                return i;
            }
            self.data.swap(i, j);
            i += 1;
            j -= 1;
        }
    }

    /// Sorts a range with a few elements out of place. Returns whether
    /// it is sorted.
    fn partial_insertion_sort(&mut self, a: usize, b: usize) -> bool {
        const MAX_STEPS: usize = 5;
        const SHORTEST_SHIFTING: usize = 50;
        let mut i = a + 1;
        for _ in 0..MAX_STEPS {
            while i < b && !self.lt(i, i - 1) {
                i += 1;
            }
            if i == b {
                return true;
            }
            if b - a < SHORTEST_SHIFTING {
                return false;
            }
            self.data.swap(i, i - 1);
            if i - a >= 2 {
                self.shift_down(i - 1);
            }
            if b - i >= 2 {
                self.shift_up(i + 1, b);
            }
        }
        false
    }

    /// Moves the element at `from` down to its place among the sorted
    /// ones before it. Go stops at the index 1, not at the start of the
    /// range.
    fn shift_down(&mut self, from: usize) {
        let mut j = from;
        while j >= 1 && self.lt(j, j - 1) {
            self.data.swap(j, j - 1);
            j -= 1;
        }
    }

    /// Moves the element before `from` up to its place among the sorted
    /// ones from there to `b`.
    fn shift_up(&mut self, from: usize, b: usize) {
        let mut j = from;
        while j < b && self.lt(j, j - 1) {
            self.data.swap(j, j - 1);
            j += 1;
        }
    }

    /// Swaps three elements in the middle with others, chosen by a
    /// random number generator that starts from the length.
    fn break_patterns(&mut self, a: usize, b: usize) {
        let length = b - a;
        if length < 8 {
            return;
        }
        let mut random = u64::try_from(length).unwrap_or(u64::MAX);
        let modulus = 1_u64 << random.bit_width();
        let middle = a + (length / 4) * 2;
        for idx in middle - 1..=middle + 1 {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let mut other = usize::try_from(random & (modulus - 1)).unwrap_or(0);
            if other >= length {
                other -= length;
            }
            self.data.swap(idx, a + other);
        }
    }

    /// Chooses a pivot: the median of three elements, or of three such
    /// medians in a long range.
    fn choose_pivot(&mut self, a: usize, b: usize) -> (usize, Hint) {
        const SHORTEST_NINTHER: usize = 50;
        const MAX_SWAPS: usize = 4 * 3;
        let length = b - a;
        let mut swaps = 0;
        let quarter = length / 4;
        let (mut low, mut mid, mut high) = (a + quarter, a + quarter * 2, a + quarter * 3);
        if length >= 8 {
            if length >= SHORTEST_NINTHER {
                low = self.median(low - 1, low, low + 1, &mut swaps);
                mid = self.median(mid - 1, mid, mid + 1, &mut swaps);
                high = self.median(high - 1, high, high + 1, &mut swaps);
            }
            mid = self.median(low, mid, high, &mut swaps);
        }
        let hint = match swaps {
            0 => Hint::Increasing,
            MAX_SWAPS => Hint::Decreasing,
            _ => Hint::Unknown,
        };
        (mid, hint)
    }

    /// The two indexes with the one of the smaller element first.
    fn order2(&mut self, a: usize, b: usize, swaps: &mut usize) -> (usize, usize) {
        if self.lt(b, a) {
            *swaps += 1;
            return (b, a);
        }
        (a, b)
    }

    /// The index of the median of three elements.
    fn median(&mut self, a: usize, b: usize, c: usize, swaps: &mut usize) -> usize {
        let (a, b) = self.order2(a, b, swaps);
        let (b, _) = self.order2(b, c, swaps);
        let (_, b) = self.order2(a, b, swaps);
        b
    }
}
