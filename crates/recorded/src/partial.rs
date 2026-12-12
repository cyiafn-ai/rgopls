//! Records compared where not every one has an answer yet.

use super::judge;

/// How many records a comparison read, and how many of them had no
/// answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partial {
    /// Every record, with or without an answer.
    pub records: usize,
    /// The records `answer` gave `None` for.
    pub unanswered: usize,
}

/// The same as [`compare`](crate::compare), for code that declines
/// some inputs: `answer` gives `None` for a record it has no answer
/// for, and that record is counted and not compared.
///
/// The test then asserts how many records may be without an answer,
/// so that code that declines more than it did fails.
///
/// # Errors
///
/// Returns the report of `compare`.
pub fn compare_partial<F>(recorded: &[u8], answer: F) -> Result<Partial, String>
where
    F: FnMut(&[u8]) -> Option<String>,
{
    let judged = judge(recorded, answer, |go, got| go == got);
    let unanswered = judged.unanswered;
    let records = judged.result()?;
    Ok(Partial {
        records,
        unanswered,
    })
}

#[cfg(test)]
mod tests {
    use super::{Partial, compare_partial};

    #[test]
    fn a_record_without_an_answer_is_counted_and_not_compared() {
        let recorded = b"\"a\"\t\"A\"\n\"b\"\t\"x\"\n\"c\"\t\"C\"\n";
        let upper =
            |input: &[u8]| String::from_utf8_lossy(&input.to_ascii_uppercase()).into_owned();
        let but =
            |skipped: &'static [u8]| move |input: &[u8]| (input != skipped).then(|| upper(input));
        let want = Partial {
            records: 3,
            unanswered: 1,
        };
        assert_eq!(compare_partial(recorded, but(b"b")), Ok(want));
        // An answer that is given is compared.
        let report = compare_partial(recorded, but(b"c")).unwrap_err();
        assert_eq!(report, "1 of 3 records differ\nb\n  x\n  B\n");
    }
}
