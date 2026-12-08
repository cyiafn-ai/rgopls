//! Times an operation for a benchmark, and prints it as one line.
//!
//! Every benchmark of the workspace is an example that calls [`report`]
//! once for each case, and has a Go program beside it that does the same
//! for the Go original through `tools/gostopwatch`. The two outputs have
//! the same lines, so `join` puts them side by side.
//!
//! A line is the name of the case, the median, lowest and highest time of
//! one operation in nanoseconds over [`SAMPLES`] samples, and how much
//! work one operation did. The work is there because an operation that
//! does nothing is fast: the two programs must report the same work.

mod memory;
mod process;
mod sample;

use std::fmt;
use std::hint::black_box;
use std::io::{self, Write as _};
use std::time::{Duration, Instant};

pub use memory::{memory, weigh};
pub use process::{files, grow};
pub use sample::go_file;

/// How long one sample runs, about.
pub const SAMPLE: Duration = Duration::from_millis(20);

/// How many samples a case takes.
pub const SAMPLES: usize = 7;

/// The most operations in one sample.
const MAX_ROUNDS: u32 = 1 << 23;

/// The time of one operation over the samples of a case, in nanoseconds,
/// and the work one operation did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// The median of the samples.
    pub median: f64,
    /// The fastest sample.
    pub low: f64,
    /// The slowest sample.
    pub high: f64,
    /// What the operation returned.
    pub work: usize,
}

impl fmt::Display for Timing {
    /// Writes the columns after the name, separated by tabs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            median,
            low,
            high,
            work,
        } = self;
        write!(f, "{median:.0}\t{low:.0}\t{high:.0}\t{work}")
    }
}

/// The time of one operation in nanoseconds, from one sample of `rounds`
/// operations.
fn sample<F: FnMut() -> usize>(rounds: u32, operation: &mut F) -> f64 {
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(operation());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(rounds)
}

/// How many operations make one sample: the number is doubled until twice
/// as many would run longer than [`SAMPLE`]. One run is no measure of a
/// fast operation, because reading the clock takes longer than it does.
fn calibrate<F: FnMut() -> usize>(operation: &mut F) -> u32 {
    let budget = SAMPLE.as_secs_f64() * 1e9;
    let mut rounds = 1;
    while rounds < MAX_ROUNDS && sample(rounds, operation) * f64::from(rounds * 2) <= budget {
        rounds *= 2;
    }
    rounds
}

/// Times `operation`, which returns the work it did.
pub fn time<F: FnMut() -> usize>(mut operation: F) -> Timing {
    let work = operation();
    let rounds = calibrate(&mut operation);
    let mut times = [0.0; SAMPLES];
    for time in &mut times {
        *time = sample(rounds, &mut operation);
    }
    times.sort_by(f64::total_cmp);
    let [low, .., high] = times;
    let median = times.get(SAMPLES / 2).copied().unwrap_or(low);
    Timing {
        median,
        low,
        high,
        work,
    }
}

/// Times `operation` and prints its line on standard output.
///
/// # Errors
///
/// When standard output cannot be written to.
pub fn report<F: FnMut() -> usize>(name: &str, operation: F) -> io::Result<()> {
    let timing = time(operation);
    writeln!(io::stdout().lock(), "{name}\t{timing}")
}

#[cfg(test)]
mod tests {
    use super::{SAMPLE, SAMPLES, Timing, time};

    #[test]
    fn timing_reports_the_work_and_ordered_times() {
        let mut calls = 0_usize;
        let timing = time(|| {
            calls += 1;
            42
        });
        assert_eq!(timing.work, 42);
        assert!(timing.low > 0.0, "{timing:?}");
        assert!(
            timing.low <= timing.median && timing.median <= timing.high,
            "{timing:?}"
        );
        // The samples of an operation this fast are filled, not one run each.
        assert!(calls > 1000 * SAMPLES, "only {calls} calls");
        assert!(
            timing.high < SAMPLE.as_secs_f64() * 1e9,
            "nanoseconds for one operation, not for a sample: {timing:?}"
        );
    }

    #[test]
    fn a_timing_prints_whole_nanoseconds_between_tabs() {
        let timing = Timing {
            median: 12.4,
            low: 9.6,
            high: 100.0,
            work: 3,
        };
        assert_eq!(timing.to_string(), "12\t10\t100\t3");
    }
}
