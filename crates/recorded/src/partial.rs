//! Records compared where not every one has an answer yet.

use super::{file, judge};

/// How many records a comparison read, and how many of them had no
/// answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partial {
    /// Every record, with or without an answer.
    pub records: usize,
    /// The records `answer` gave `None` for.
    pub unanswered: usize,
}

impl Partial {
    /// Whether there are at least `least` records and at most one in
    /// `share` of them is without an answer.
    ///
    /// # Errors
    ///
    /// The counts, when there are too few records or too many
    /// without an answer.
    pub fn enough(self, least: usize, share: usize) -> Result<(), String> {
        if self.records >= least && self.unanswered.saturating_mul(share) <= self.records {
            return Ok(());
        }
        Err(format!(
            "{self:?}: want {least} records or more, one in {share} unanswered at most"
        ))
    }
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

/// Compares as [`compare_partial`] the records of [`file()`] for
/// `variable`, and asks for [`Partial::enough`] of them with `least`
/// and `share`. Without the variable there is nothing to compare.
///
/// # Errors
///
/// Returns the report of [`compare_partial`] or of
/// [`Partial::enough`], or why the file cannot be read.
pub fn compare_file_partial<F>(
    variable: &str,
    answer: F,
    least: usize,
    share: usize,
) -> Result<(), String>
where
    F: FnMut(&[u8]) -> Option<String>,
{
    let Some(recorded) = file(variable)? else {
        return Ok(());
    };
    compare_partial(&recorded, answer)?.enough(least, share)
}

#[cfg(test)]
mod tests {
    use super::{Partial, compare_file_partial, compare_partial};

    #[test]
    fn a_file_needs_enough_records_and_enough_answers() {
        let all = |_: &[u8]| Some(String::new());
        assert_eq!(
            compare_file_partial("RECORDED_TEST_NOT_SET", all, 1, 1),
            Ok(())
        );
        let counted = Partial {
            records: 30,
            unanswered: 3,
        };
        assert_eq!(counted.enough(30, 10), Ok(()));
        let few = "Partial { records: 30, unanswered: 3 }: want 31 records or more, \
                   one in 10 unanswered at most";
        assert_eq!(counted.enough(31, 10), Err(few.to_owned()));
        assert!(counted.enough(30, 11).is_err());
    }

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
