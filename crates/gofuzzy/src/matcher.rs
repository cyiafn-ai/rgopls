//! gopls's `fuzzy.Matcher`: how well a candidate matches a pattern,
//! scored by dynamic programming over the bytes of both.

use crate::roles::{Role, roles};

/// The longest candidate the matcher reads, in bytes: it scores only
/// the start of a longer one.
pub const MAX_INPUT_SIZE: usize = 127;
/// The longest pattern the matcher keeps, in bytes: it cuts a longer
/// one.
pub const MAX_PATTERN_SIZE: usize = 63;

/// The score of a match that cannot be.
const MIN_SCORE: i32 = -10_000;
/// One row of the table: a column for each pattern length.
const ROW: usize = MAX_PATTERN_SIZE + 1;
/// The bonus for each byte of a run of matched bytes.
const CONSECUTIVE: i32 = 2;

/// A score and whether the best way to it matched the byte before, as
/// Go packs them: the score shifted left one bit, and that bit.
#[derive(Clone, Copy, Debug)]
struct Score(i32);

impl Score {
    /// The score of a cell no match reaches.
    const NONE: Self = Self(MIN_SCORE << 1);

    fn new(value: i32, took: bool) -> Self {
        Self((value << 1) + i32::from(took))
    }

    const fn value(self) -> i32 {
        self.0 >> 1
    }

    const fn took(self) -> bool {
        self.0 & 1 == 1
    }
}

/// The two scores of a cell of the table: the best when the candidate's
/// byte is skipped, and the best when it matches the pattern's byte.
#[derive(Clone, Copy, Debug)]
struct Cell {
    skip: Score,
    take: Score,
}

impl Cell {
    const NONE: Self = Self {
        skip: Score::NONE,
        take: Score::NONE,
    };

    /// Whether taking the byte scores higher than skipping it.
    const fn takes(self) -> bool {
        self.skip.value() < self.take.value()
    }

    const fn pick(self, take: bool) -> Score {
        if take { self.take } else { self.skip }
    }

    const fn best(self) -> Score {
        self.pick(self.takes())
    }
}

/// What a row of the table needs to know about the candidate.
#[derive(Clone, Copy, Debug)]
struct Row {
    /// The 1-based index of the candidate's byte.
    at: usize,
    role: Role,
    /// Segments from here to the end of the candidate, counting this one.
    segments_left: usize,
    /// Where the candidate's last segment starts.
    last_segment: usize,
}

/// Scores candidates against one pattern. It keeps the table of its
/// last candidate, which [`Matcher::matched_ranges`] reads, so it
/// scores one candidate at a time.
#[derive(Debug)]
pub struct Matcher {
    pattern: Box<[u8]>,
    lower: Box<[u8]>,
    /// How many bytes of the pattern a match inside a word must start
    /// with: three, or the whole pattern if it is shorter.
    short: usize,
    /// Whether the pattern has a capital, so that case counts.
    case_sensitive: bool,
    pattern_roles: Box<[Role]>,
    scale: f32,
    /// The last candidate, cut to [`MAX_INPUT_SIZE`], its lower case and
    /// the roles of its bytes.
    input: Vec<u8>,
    input_lower: Vec<u8>,
    roles: Vec<Role>,
    /// Whether the last candidate matched.
    matched: bool,
    scores: Vec<Cell>,
}

impl Matcher {
    /// A matcher for `pattern`, which it cuts to [`MAX_PATTERN_SIZE`]
    /// bytes.
    #[must_use]
    pub fn new(pattern: &str) -> Self {
        let bytes = pattern.as_bytes();
        let pattern = bytes.get(..MAX_PATTERN_SIZE).unwrap_or(bytes);
        let lower = pattern.to_ascii_lowercase();
        let mut pattern_roles = Vec::new();
        roles(pattern, &mut pattern_roles);
        let quarter = u8::try_from(pattern.len() * 4).map_or(0.0, f32::from);
        Self {
            short: pattern.len().min(3),
            case_sensitive: lower != pattern,
            pattern: pattern.into(),
            lower: lower.into(),
            pattern_roles: pattern_roles.into(),
            scale: if pattern.is_empty() {
                0.0
            } else {
                1.0 / quarter
            },
            input: Vec::with_capacity(MAX_INPUT_SIZE),
            input_lower: Vec::with_capacity(MAX_INPUT_SIZE),
            roles: Vec::with_capacity(MAX_INPUT_SIZE),
            matched: false,
            scores: vec![Cell::NONE; (MAX_INPUT_SIZE + 1) * ROW],
        }
    }

    /// The score of `candidate`: 0 for no match, 1 for a perfect one.
    pub fn score(&mut self, candidate: &str) -> f32 {
        self.score_chunks(&[candidate])
    }

    /// The score of the candidate that `chunks` spell when joined.
    pub fn score_chunks(&mut self, chunks: &[&str]) -> f32 {
        self.input.clear();
        for chunk in chunks {
            let room = MAX_INPUT_SIZE - self.input.len();
            let bytes = chunk.as_bytes();
            self.input
                .extend_from_slice(bytes.get(..room).unwrap_or(bytes));
        }
        self.input_lower.clone_from(&self.input);
        self.input_lower.make_ascii_lowercase();
        if self.pattern.is_empty() {
            // An empty pattern matches every candidate perfectly.
            return 1.0;
        }
        let score = self.best_score();
        self.matched = score.is_some();
        match score {
            None => 0.0,
            Some(_) if self.pattern.len() == self.input.len() => 1.0,
            Some(score) => {
                let score = i16::try_from(score.max(0)).map_or(f32::MAX, f32::from);
                (score * self.scale).min(1.0)
            }
        }
    }

    /// The score of the best match of the last candidate, when it has one
    /// that is not poor.
    fn best_score(&mut self) -> Option<i32> {
        if !self.is_subsequence() {
            return None;
        }
        let score = self.compute();
        (score > MIN_SCORE / 2 && !self.poor_match()).then_some(score)
    }

    /// The bytes of the last candidate that the pattern matched, as
    /// `[start, end)` offsets one after the other.
    #[must_use]
    pub fn matched_ranges(&self) -> Vec<usize> {
        let mut ranges = Vec::new();
        if self.pattern.is_empty() || !self.matched {
            return ranges;
        }
        let last = self.cell(self.input.len(), self.pattern.len());
        if last.skip.value() < MIN_SCORE / 2 && last.take.value() < MIN_SCORE / 2 {
            return ranges;
        }
        for step in self.trace().filter(|step| step.took) {
            if let Some(end) = ranges.last_mut().filter(|end| **end == step.at) {
                *end = step.at - 1;
            } else {
                ranges.extend([step.at, step.at - 1]);
            }
        }
        ranges.reverse();
        ranges
    }

    /// The steps of the best match of the last candidate, from its end
    /// back to its start.
    const fn trace(&self) -> Trace<'_> {
        let (at, j) = (self.input.len(), self.pattern.len());
        Trace {
            matcher: self,
            at,
            j,
            take: false,
            started: false,
        }
    }

    /// Whether the pattern's bytes all appear in the candidate in order,
    /// whatever their case. If so the roles of the candidate's bytes are
    /// known after.
    fn is_subsequence(&mut self) -> bool {
        let mut wanted = self.lower.iter();
        let mut next = wanted.next();
        for byte in &self.input_lower {
            if next == Some(byte) {
                next = wanted.next();
            }
        }
        if next.is_some() {
            return false;
        }
        roles(&self.input, &mut self.roles);
        true
    }

    fn cell(&self, at: usize, j: usize) -> Cell {
        self.scores.get(at * ROW + j).copied().unwrap_or(Cell::NONE)
    }

    fn cell_mut(&mut self, at: usize, j: usize) -> Option<&mut Cell> {
        self.scores.get_mut(at * ROW + j)
    }

    /// Fills the table for the last candidate and returns its best score.
    fn compute(&mut self) -> i32 {
        for j in 0..=self.pattern.len() {
            if let Some(cell) = self.cell_mut(0, j) {
                *cell = Cell::NONE;
            }
        }
        if let Some(start) = self.cell_mut(0, 0) {
            start.skip = Score::new(0, false);
        }
        let separators = self.roles.iter().filter(|&&role| role == Role::Sep);
        let mut segments_left = 1 + separators.count();
        let last_segment = self
            .roles
            .iter()
            .rposition(|&role| role == Role::Sep)
            .map_or(0, |at| at + 1);
        for at in 1..=self.input.len() {
            let role = self.roles.get(at - 1).copied().unwrap_or(Role::None);
            if role == Role::Sep && segments_left > 1 {
                segments_left -= 1;
            }
            let row = Row {
                at,
                role,
                segments_left,
                last_segment,
            };
            self.fill(row);
        }
        self.cell(self.input.len(), self.pattern.len())
            .best()
            .value()
    }

    /// Fills one row of the table.
    fn fill(&mut self, row: Row) {
        let Row {
            at, last_segment, ..
        } = row;
        let penalty = i32::from(at == 1 || at - 1 == last_segment);
        for j in 0..=self.pattern.len() {
            let before = self.cell(at - 1, j);
            let take = before.takes();
            let mut skip = before.pick(take).value();
            if j != self.pattern.len() {
                // Bytes after the last match cost nothing.
                skip -= penalty;
            }
            let mut cell = Cell {
                skip: Score::new(skip, take),
                take: Score::NONE,
            };
            if let Some(gain) = self.gain(row, j) {
                cell.take = self.take_score(row, j, gain);
            }
            if let Some(slot) = self.cell_mut(at, j) {
                *slot = cell;
            }
        }
    }

    /// The best score of matching byte `j` of the pattern (1-based) to
    /// the byte of `row`, which gains `gain`.
    fn take_score(&self, row: Row, j: usize, gain: i32) -> Score {
        let diagonal = self.cell(row.at - 1, j - 1);
        let mut best = Score::NONE;
        for took in [false, true] {
            let mut score = diagonal.pick(took).value() + gain;
            if took || row.at == 1 || row.at - 1 == row.last_segment {
                score += CONSECUTIVE;
            }
            if !took && matches!(row.role, Role::Tail | Role::UcTail) {
                // A match inside a word whose byte before was not matched.
                score -= 3;
            }
            if score > best.value() {
                best = Score::new(score, took);
            }
        }
        best
    }

    /// What matching byte `j` of the pattern (1-based) to the byte of
    /// `row` scores, or `None` when they cannot match.
    fn gain(&self, row: Row, j: usize) -> Option<i32> {
        let at = row.at - 1;
        let lower = *self.input_lower.get(at)?;
        if j == 0 || self.lower.get(j - 1) != Some(&lower) {
            return None;
        }
        let pattern_role = *self.pattern_roles.get(j - 1)?;
        let head_on_tail = row.role == Role::Tail && pattern_role == Role::Head;
        if head_on_tail {
            // Only the pattern's first byte may match inside a word, and
            // only if the word goes on with the pattern's first bytes.
            let short = self.lower.get(..self.short)?;
            if j > 1 || !self.input_lower.get(at..)?.starts_with(short) {
                return None;
            }
        }
        let same_case = self.input.get(at) == self.pattern.get(j - 1);
        let mut gain = i32::from(row.segments_left <= 1);
        gain += i32::from(same_case || row.role == Role::Head && !self.case_sensitive);
        gain -= i32::from(head_on_tail);
        if j == 1 && row.role == Role::Tail {
            gain -= 4;
        }
        Some(gain)
    }

    /// Whether the best match of the last candidate has two short runs
    /// inside words.
    fn poor_match(&self) -> bool {
        if self.pattern.len() < 2 {
            return false;
        }
        let (mut counter, mut run) = (0, 0);
        for step in self.trace() {
            if !step.took {
                run = 0;
                continue;
            }
            run += 1;
            let tail = self.roles.get(step.at - 1) == Some(&Role::Tail);
            counter += usize::from(!step.after_gap_free && run < 3 && tail);
            if counter > 1 {
                return true;
            }
        }
        false
    }
}

/// The name in `names` most like `pattern`, or `""`: gopls's
/// `fuzzy.BestMatch`. Where a name does not match the pattern, the
/// pattern is scored against the name.
#[must_use]
pub fn best_match<'n>(pattern: &str, names: &[&'n str]) -> &'n str {
    let mut fuzz = Matcher::new(pattern);
    let (mut best, mut high) = ("", 0.0);
    for &name in names {
        let score = fuzz.score(name);
        if score > high {
            (best, high) = (name, score);
        } else if score <= 0.0 {
            let reverse = Matcher::new(name).score(pattern);
            if reverse > high {
                (best, high) = (name, reverse);
            }
        }
    }
    best
}

/// A step back through the table along the best match.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// The 1-based index of the candidate's byte.
    at: usize,
    /// Whether the match takes the byte.
    took: bool,
    /// Whether the match also took the byte before.
    after_gap_free: bool,
}

/// Walks the best match of a [`Matcher`]'s last candidate back from its
/// end, as Go's `MatchedRanges` and `poorMatch` do.
#[derive(Debug)]
struct Trace<'m> {
    matcher: &'m Matcher,
    at: usize,
    j: usize,
    take: bool,
    started: bool,
}

impl Iterator for Trace<'_> {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        if !self.started {
            self.started = true;
            self.take = self.matcher.cell(self.at, self.j).takes();
        }
        if self.at == 0 {
            return None;
        }
        let took = self.take;
        self.take = self.matcher.cell(self.at, self.j).pick(took).took();
        let step = Step {
            at: self.at,
            took,
            after_gap_free: self.take,
        };
        if took {
            self.j = self.j.saturating_sub(1);
        }
        self.at -= 1;
        Some(step)
    }
}
