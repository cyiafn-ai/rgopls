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

use gosyntax::literal::unquote_bytes;

mod wire;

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
pub fn compare<F>(recorded: &[u8], mut answer: F) -> Result<usize, String>
where
    F: FnMut(&[u8]) -> String,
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
        if got.as_bytes() == &*parts.answer {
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

/// Compares `answer` with the file of records that the environment
/// variable `variable` names, and returns how many records it has.
///
/// Without the variable there is nothing to compare and the result is
/// `None`: the gate does not need Go.
///
/// # Errors
///
/// Returns the report of [`compare`], or why the file cannot be read.
pub fn compare_file<F>(variable: &str, answer: F) -> Result<Option<usize>, String>
where
    F: FnMut(&[u8]) -> String,
{
    let Some(path) = env::var_os(variable) else {
        return Ok(None);
    };
    let recorded = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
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
    use super::{compare, compare_file};

    /// What the tests answer: the input in upper case.
    fn upper(input: &[u8]) -> String {
        String::from_utf8_lossy(&input.to_ascii_uppercase()).into_owned()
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
    }

    #[test]
    fn only_the_first_differences_are_shown() {
        let recorded = "\"a\"\t\"b\"\n".repeat(8);
        let report = compare(recorded.as_bytes(), upper).unwrap_err();
        assert!(report.starts_with("8 of 8 records differ\n"), "{report}");
        assert_eq!(report.matches("a\n  b\n  A\n").count(), 5);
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
