//! Times the engine on searches of the kinds gopls makes, and prints one
//! line per case: the name, the median, lowest and highest time of one
//! operation in nanoseconds over seven samples, and how much work one
//! operation did, so that a wrong answer shows up beside a fast time.
//!
//! `tools/gobench` is the same program for Go's `regexp`, with the same
//! cases and the same output.

use std::error::Error;
use std::hint::black_box;
use std::io::{self, Write as _};
use std::time::{Duration, Instant};

use goregexp::Regex;

/// One line of Go source, the haystack of the `line` cases.
const LINE: &[u8] = b"func (s *Server) didOpen(ctx context.Context, params *protocol.DidOpenTextDocumentParams) error {";

/// The lines that the haystack of the `file` cases repeats.
const SOURCE: [&[u8]; 5] = [
    LINE,
    b"\n",
    b"\t// See golang/go#12345 and https://go.dev/issue/12345 for the details.\n",
    b"\tif err := s.didModifyFiles(ctx, modifications, FromDidOpen); err != nil {\n",
    b"\t\treturn fmt.Errorf(\"could not open %s: %w\", params.TextDocument.URI, err)\n",
];

/// How long one sample runs.
const SAMPLE: Duration = Duration::from_millis(20);

/// How many samples a case takes.
const SAMPLES: usize = 7;

/// What a case does with its pattern.
#[derive(Clone, Copy)]
enum Call {
    /// `Regex::new`, on the pattern alone.
    Compile,
    /// `Regex::is_match`.
    IsMatch,
    /// `Regex::find`.
    Find,
    /// `Regex::captures`.
    Captures,
    /// `Regex::find_all`.
    FindAll,
}

/// One row of the benchmark.
struct Case {
    name: &'static str,
    call: Call,
    pattern: &'static str,
}

const fn case(name: &'static str, call: Call, pattern: &'static str) -> Case {
    Case {
        name,
        call,
        pattern,
    }
}

/// Searches of one line, as gopls makes for each comment, name or message.
const ON_LINE: [Case; 10] = [
    case("compile", Call::Compile, r"func \((\w+) \*?(\w+)\) (\w+)\("),
    case("compile/fold", Call::Compile, r"(?i)[\x{80}-\x{10FFFF}]"),
    case("compile/unicode", Call::Compile, r"(?i)[\p{L}\p{M}\p{N}]+"),
    case("line/literal", Call::Find, "didOpen"),
    case("line/fold", Call::Find, "(?i)DIDOPEN"),
    case(
        "line/groups",
        Call::Captures,
        r"func \((\w+) \*?(\w+)\) (\w+)\(",
    ),
    case("line/anchored", Call::Find, r"^func .*\{$"),
    case("line/word", Call::FindAll, r"\bparams\b"),
    case("line/miss", Call::Captures, r"(\w+)/([\w-]+)#([0-9]+)"),
    case("line/is_match", Call::IsMatch, r"\w+\.\w+\("),
];

/// Searches of a source file of 16 KiB.
const ON_FILE: [Case; 3] = [
    case("file/words", Call::FindAll, r"\w+"),
    case("file/issues", Call::FindAll, r"(\w+)/([\w-]+)#([0-9]+)"),
    case("file/word", Call::FindAll, r"\bparams\b"),
];

/// Go's own benchmark patterns, on 1 MiB of random printable text.
const ON_RANDOM: [Case; 9] = [
    case("big/easy0", Call::IsMatch, "ABCDEFGHIJKLMNOPQRSTUVWXYZ$"),
    case(
        "big/easy0i",
        Call::IsMatch,
        "(?i)ABCDEFGHIJklmnopqrstuvwxyz$",
    ),
    case(
        "big/easy1",
        Call::IsMatch,
        "A[AB]B[BC]C[CD]D[DE]E[EF]F[FG]G[GH]H[HI]I[IJ]J$",
    ),
    case(
        "big/medium",
        Call::IsMatch,
        "[XYZ]ABCDEFGHIJKLMNOPQRSTUVWXYZ$",
    ),
    case(
        "big/hard",
        Call::IsMatch,
        "[ -~]*ABCDEFGHIJKLMNOPQRSTUVWXYZ$",
    ),
    case(
        "big/hard1",
        Call::IsMatch,
        "ABCD|CDEF|EFGH|GHIJ|IJKL|KLMN|MNOP|OPQR|QRST|STUV|UVWX|WXYZ",
    ),
    case("big/word", Call::IsMatch, r"\b\w+ing\b"),
    case("big/words", Call::FindAll, r"\w+"),
    case("big/issues", Call::FindAll, r"(\w+)/([\w-]+)#([0-9]+)"),
];

/// Matches too long for the backtracker, which stops part of the way and
/// leaves each one to the Pike VM.
const ON_RUNS: [Case; 1] = [case("runs/beyond", Call::FindAll, "a*b")];

/// The text of Go's regexp benchmarks: lines of 69 random printable bytes.
fn random_text(len: usize) -> Vec<u8> {
    let mut text = Vec::with_capacity(len);
    let mut state: u32 = 1;
    for index in 1..=len {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let printable = u8::try_from((state >> 16) % (0x7e - 0x20) + 0x20);
        let newline = index.is_multiple_of(70);
        text.push(if newline {
            b'\n'
        } else {
            printable.unwrap_or(b' ')
        });
    }
    text
}

/// A Go source file of `len` bytes.
fn source_text(len: usize) -> Vec<u8> {
    SOURCE
        .iter()
        .copied()
        .cycle()
        .flatten()
        .copied()
        .take(len)
        .collect()
}

/// `len` bytes of `a` with a `b` after every 59,999 of them.
fn runs_text(len: usize) -> Vec<u8> {
    let byte = |index: usize| {
        if index.is_multiple_of(60_000) {
            b'b'
        } else {
            b'a'
        }
    };
    (1..=len).map(byte).collect()
}

/// Runs the case once and returns how much work it did: the matches found,
/// or the groups of the one match.
fn run(regex: &Regex, call: Call, pattern: &str, haystack: &[u8]) -> usize {
    match call {
        Call::Compile => usize::from(Regex::new(black_box(pattern)).is_ok()),
        Call::IsMatch => usize::from(regex.is_match(haystack)),
        Call::Find => usize::from(regex.find(haystack).is_some()),
        Call::Captures => regex.captures(haystack).map_or(0, |found| found.len()),
        Call::FindAll => regex.find_all(haystack).len(),
    }
}

/// The time of one operation in nanoseconds, from one sample of `rounds`
/// operations.
fn sample(rounds: u32, mut operation: impl FnMut() -> usize) -> f64 {
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(operation());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(rounds)
}

/// Times one case and prints its line.
fn measure(case: &Case, haystack: &[u8]) -> Result<(), Box<dyn Error>> {
    let regex = Regex::new(case.pattern)?;
    let operation = || run(&regex, case.call, case.pattern, black_box(haystack));
    let work = operation();
    let once = sample(1, operation).max(1.0);
    let wanted = (SAMPLE.as_secs_f64() * 1e9 / once).clamp(1.0, 1e7);
    let rounds = (1..=10_000_000)
        .rev()
        .find(|&rounds| f64::from(rounds) <= wanted);
    let rounds = rounds.unwrap_or(1);
    let mut times = [0.0; SAMPLES];
    for time in &mut times {
        *time = sample(rounds, operation);
    }
    times.sort_by(f64::total_cmp);
    let [low, .., high] = times;
    let median = times.get(SAMPLES / 2).copied().unwrap_or(low);
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{}\t{median:.0}\t{low:.0}\t{high:.0}\t{work}",
        case.name
    )?;
    Ok(())
}

/// Times each of `cases` on `haystack`.
fn measure_all(cases: &[Case], haystack: &[u8]) -> Result<(), Box<dyn Error>> {
    cases.iter().try_for_each(|case| measure(case, haystack))
}

fn main() -> Result<(), Box<dyn Error>> {
    measure_all(&ON_LINE, LINE)?;
    measure_all(&ON_FILE, &source_text(16 << 10))?;
    measure_all(&ON_RANDOM, &random_text(1 << 20))?;
    measure_all(&ON_RUNS, &runs_text(1 << 20))
}
