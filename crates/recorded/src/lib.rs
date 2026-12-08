//! Compares answers with the ones a Go program recorded.
//!
//! A record is a line with an input, a tab and Go's answer for the input,
//! each quoted as Go's `strconv.Quote` writes a string.

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ScopedJoinHandle};

use gosyntax::literal::unquote_bytes;

mod limit;
mod wire;

pub use limit::within;
pub use wire::Wire;

/// How many differing records a report shows.
const SHOWN: usize = 5;

/// Compares what `answer` makes of the input of each record in `recorded`
/// with Go's answer there, and returns how many records there are.
///
/// # Errors
///
/// Returns a report of the records that differ or are no record. For
/// each of the first few it shows three lines: the input, Go's answer and
/// the answer given.
pub fn compare<F>(recorded: &[u8], answer: F) -> Result<usize, String>
where
    F: FnMut(&[u8]) -> String,
{
    judge(recorded, answer, |go, got| go == got)
}

/// The line between two answers in a record for [`compare_among`].
const OR: &str = "\nor\n";

/// The same as [`compare`], for what Go does not answer the same every
/// time, such as what depends on the order it walks a map in.
///
/// Go's answer in a record is then every answer it was seen to give,
/// with a line `or` between two, and an answer is right when it is one
/// of them.
///
/// # Errors
///
/// Returns the report of [`compare`].
pub fn compare_among<F>(recorded: &[u8], answer: F) -> Result<usize, String>
where
    F: FnMut(&[u8]) -> String,
{
    judge(recorded, answer, |go, got| {
        let go = str::from_utf8(go).unwrap_or_default();
        go.split(OR).any(|one| one.as_bytes() == got)
    })
}

/// Compares as [`compare`] does, where `same` says whether Go's answer
/// in a record and the answer given are the same.
fn judge<F, S>(recorded: &[u8], mut answer: F, same: S) -> Result<usize, String>
where
    F: FnMut(&[u8]) -> String,
    S: Fn(&[u8], &[u8]) -> bool,
{
    let mut report = String::new();
    let mut different = 0_usize;
    let mut count = 0_usize;
    for record in recorded.split(|&byte| byte == b'\n') {
        if record.is_empty() {
            continue;
        }
        count += 1;
        let Some(parts) = parts(record) else {
            different += 1;
            report.push_str("not a record: ");
            report.push_str(&String::from_utf8_lossy(record));
            report.push('\n');
            continue;
        };
        let got = answer(&parts.input);
        if same(&parts.answer, got.as_bytes()) {
            continue;
        }
        different += 1;
        if different <= SHOWN {
            let (input, go) = (parts.input.escape_ascii(), parts.answer.escape_ascii());
            report += &[input.to_string(), go.to_string(), got].join("\n  ");
            report.push('\n');
        }
    }
    if different == 0 {
        return Ok(count);
    }
    Err(format!("{different} of {count} records differ\n{report}"))
}

/// The same as [`compare`], with the records dealt out to `threads`
/// threads.
///
/// It is for an answer that takes long when it is wrong, such as a
/// server that is waited for: the test then fails in the time of its
/// slowest share of the records.
///
/// # Errors
///
/// Returns the reports of [`compare`] for the shares that differ, one
/// after the other.
pub fn compare_on<F>(threads: usize, recorded: &[u8], answer: F) -> Result<usize, String>
where
    F: Fn(&[u8]) -> String + Sync,
{
    let mut shares = vec![Vec::new(); threads.max(1)];
    let records = recorded.split(|&byte| byte == b'\n');
    for (record, share) in records.zip((0..shares.len()).cycle()) {
        if let Some(share) = shares.get_mut(share) {
            share.extend_from_slice(record);
            share.push(b'\n');
        }
    }
    let answer = &answer;
    let results: Vec<_> = thread::scope(|scope| {
        // Every thread starts before the first is waited for.
        let mut running = Vec::with_capacity(shares.len());
        for share in &shares {
            running.push(scope.spawn(move || compare(share, answer)));
        }
        running.into_iter().map(ScopedJoinHandle::join).collect()
    });
    let (mut count, mut report) = (0, String::new());
    for result in results {
        match result {
            Ok(Ok(records)) => count += records,
            Ok(Err(differences)) => report.push_str(&differences),
            Err(_) => report.push_str("an answer panicked\n"),
        }
    }
    if report.is_empty() {
        return Ok(count);
    }
    Err(report)
}

/// The two halves of a record, unquoted.
struct Parts {
    input: Vec<u8>,
    answer: Vec<u8>,
}

fn parts(record: &[u8]) -> Option<Parts> {
    let tab = record.iter().position(|&byte| byte == b'\t')?;
    let (input, answer) = record.split_at_checked(tab)?;
    let input = unquote_bytes(input).ok()?.into_owned();
    let answer = unquote_bytes(answer.get(1..)?).ok()?.into_owned();
    Some(Parts { input, answer })
}

/// The length of the longest answer that [`shorten`] leaves as it is.
const LONGEST: usize = 64;

/// A long answer as a recorder that keeps its file small writes it:
/// `#`, the FNV-1a hash of the answer in sixteen digits, a space and
/// its length. An answer of 64 bytes or less is itself.
///
/// The Go side is `shorten` in `crates/gobig/tools/gofixtures`.
#[must_use]
pub fn shorten(text: String) -> String {
    if text.len() <= LONGEST {
        return text;
    }
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{hash:016x} {}", text.len())
}

/// The records in the file that the environment variable `variable`
/// names: what a Go program wrote outside the gate.
///
/// Without the variable there is nothing to compare and the result is
/// `None`: the gate does not need Go.
///
/// # Errors
///
/// Why the file cannot be read.
pub fn file(variable: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(path) = env::var_os(variable) else {
        return Ok(None);
    };
    let recorded = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some(recorded))
}

/// Compares `answer` with the records of [`file()`] for `variable`, and
/// returns how many there are, or `None` without the variable.
///
/// # Errors
///
/// Returns the report of [`compare`], or why the file cannot be read.
pub fn compare_file<F>(variable: &str, answer: F) -> Result<Option<usize>, String>
where
    F: FnMut(&[u8]) -> String,
{
    let Some(recorded) = file(variable)? else {
        return Ok(None);
    };
    compare(&recorded, answer).map(Some)
}

/// Makes a new, empty directory for a test under the directory for
/// temporary files. `label` says in its name which crate made it.
///
/// # Errors
///
/// When the directory cannot be made.
pub fn scratch(label: &str) -> io::Result<PathBuf> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let root = env::temp_dir().join(format!("rgopls-{label}-{}-{count}", process::id()));
    fs::create_dir_all(&root)?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::{compare, compare_among, compare_file, compare_on, shorten};

    /// What the tests answer: the input in upper case.
    fn upper(input: &[u8]) -> String {
        String::from_utf8_lossy(&input.to_ascii_uppercase()).into_owned()
    }

    #[test]
    fn one_of_the_answers_go_gave_is_right() {
        let recorded = b"\"a\"\t\"x\\nor\\nA\"\n\"b\"\t\"B\"\n";
        assert_eq!(compare_among(recorded, upper), Ok(2));
        // Without the line between them the two are one answer.
        let first = |report: String| report.lines().next().map(str::to_owned);
        let differ = Err(Some("1 of 2 records differ".to_owned()));
        assert_eq!(compare(recorded, upper).map_err(first), differ);
        // An answer is one of them whole, not a part and not more.
        let more = b"\"a\"\t\"x\\nor\\nA\\nor\"\n\"b\"\t\"or\\nB\"\n";
        let differ = Err(Some("2 of 2 records differ".to_owned()));
        assert_eq!(compare_among(more, upper).map_err(first), differ);
    }

    #[test]
    fn a_long_answer_is_its_hash_and_its_length() {
        assert_eq!(shorten("a".repeat(64)), "a".repeat(64));
        // What Go's `hash/fnv` gives for 65 times `a`.
        assert_eq!(shorten("a".repeat(65)), "#8087e9a889f8a14c 65");
        assert_eq!(shorten(String::new()), "");
    }

    #[test]
    fn equal_answers_are_counted() {
        let recorded = b"\"a\"\t\"A\"\n\"b\\n\"\t\"B\\n\"\n\n\"\\xffc\"\t\"\\ufffdC\"\n";
        assert_eq!(compare(recorded, upper), Ok(3));
        assert_eq!(compare(b"", upper), Ok(0));
    }

    #[test]
    fn a_different_answer_is_reported_with_both_sides() {
        let report = compare(b"\"a\"\t\"A\"\n\"b\"\t\"x\\ty\"\n", upper).unwrap_err();
        assert_eq!(report, "1 of 2 records differ\nb\n  x\\ty\n  B\n");
        // Go's answer may not go on where the answer given ends.
        let report = compare(b"\"a\"\t\"AB\"\n", upper).unwrap_err();
        assert_eq!(report, "1 of 1 records differ\na\n  AB\n  A\n");
    }

    #[test]
    fn only_the_first_differences_are_shown() {
        let recorded = "\"a\"\t\"b\"\n".repeat(8);
        let report = compare(recorded.as_bytes(), upper).unwrap_err();
        assert!(report.starts_with("8 of 8 records differ\n"), "{report}");
        assert_eq!(report.matches("a\n  b\n  A\n").count(), 5);
    }

    #[test]
    fn records_dealt_out_to_threads_are_all_compared() {
        let recorded = "\"a\"\t\"A\"\n\"b\"\t\"B\"\n\"c\"\t\"C\"\n\"d\"\t\"D\"\n\"e\"\t\"E\"\n";
        for threads in [0, 1, 2, 3, 9] {
            assert_eq!(compare_on(threads, recorded.as_bytes(), upper), Ok(5));
        }
        // Each share reports its own differences: with two threads the
        // second and the fourth record are in one, the third in the other.
        let wrong = recorded
            .replace('B', "x")
            .replace('C', "y")
            .replace('D', "z");
        let report = compare_on(2, wrong.as_bytes(), upper).unwrap_err();
        let want =
            "1 of 3 records differ\nc\n  y\n  C\n2 of 2 records differ\nb\n  x\n  B\nd\n  z\n  D\n";
        assert_eq!(report, want);
    }

    #[test]
    fn an_answer_that_panics_is_reported() {
        let panics = |input: &[u8]| {
            assert_ne!(input, b"b", "the answer to b");
            upper(input)
        };
        let report = compare_on(2, b"\"a\"\t\"A\"\n\"b\"\t\"B\"\n", panics);
        assert_eq!(report.unwrap_err(), "an answer panicked\n");
    }

    #[test]
    fn a_line_that_is_no_record_is_a_difference() {
        for damaged in ["\"a\" \"A\"\n", "\"a\"\tA\n", "a\t\"A\"\n", "\"a\"\t\n"] {
            let report = compare(damaged.as_bytes(), upper).unwrap_err();
            assert!(
                report.starts_with("1 of 1 records differ\nnot a record: "),
                "{report}"
            );
        }
    }

    #[test]
    fn a_variable_that_is_not_set_compares_nothing() {
        assert_eq!(compare_file("RECORDED_TEST_NOT_SET", upper), Ok(None));
    }
}
