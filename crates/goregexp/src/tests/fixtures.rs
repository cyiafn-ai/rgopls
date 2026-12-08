//! A comparison with Go itself: `tools/gofixtures` records what Go's
//! `regexp` answers for thousands of patterns and texts, and this test
//! checks that the crate answers the same. It runs only when
//! `GOREGEXP_FIXTURES` names the recorded file, because the gate does not
//! depend on a Go toolchain being there.

use std::fmt::Write as _;
use std::{env, fs};

use gosyntax::literal;

use super::{WINDOWS, with_window};
use crate::{Captures, Regex};

/// Go's `FindAllSubmatchIndex`, printed as the generator prints it.
fn all_groups(regex: &Regex, text: &[u8]) -> String {
    let mut line = String::new();
    for found in regex.captures_all(text) {
        write_match(&mut line, &found);
    }
    line
}

fn write_match(line: &mut String, found: &Captures) {
    line.push('[');
    for group in 0..found.len() {
        let separator = if group == 0 { "" } else { " " };
        let written = match found.get(group) {
            Some(span) => write!(line, "{separator}{}-{}", span.start, span.end),
            None => write!(line, "{separator}-"),
        };
        written.unwrap();
    }
    line.push(']');
}

/// What the crate answers for one fixture line, in the fixture's format: a
/// tab-separated record that starts with a kind, then the quoted pattern.
/// The backtracker gets a bit vector of at most `window` bits.
fn answer(fields: &[&str], window: usize) -> Option<String> {
    let unquote = |index: usize| {
        let field = fields.get(index)?;
        literal::unquote_bytes(field.as_bytes()).ok()
    };
    let pattern = unquote(1)?;
    let regex = Regex::new(str::from_utf8(&pattern).ok()?);
    let regex = regex.map(|regex| with_window(regex, window));
    let text = unquote(2);
    let answer = match (*fields.first()?, regex) {
        ("compile", Ok(regex)) => format!("ok {}", regex.capture_count()),
        ("compile", Err(error)) => literal::quote(&error.to_string()),
        ("find", Ok(regex)) => all_groups(&regex, &text?),
        ("replace", Ok(regex)) => {
            let text = text?;
            let template = unquote(3)?;
            let (text, template) = (str::from_utf8(&text).ok()?, str::from_utf8(&template).ok()?);
            literal::quote(&regex.replace_all(text, template))
        }
        (_, Ok(_) | Err(_)) => return None,
    };
    Some(answer)
}

#[test]
fn answers_agree_with_go_on_recorded_fixtures() {
    let Ok(path) = env::var("GOREGEXP_FIXTURES") else {
        return;
    };
    let fixtures = fs::read_to_string(path).unwrap();
    let mut mismatches = Vec::new();
    let mut checked = 0;
    for line in fixtures.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let Some((want, record)) = fields.split_last() else {
            continue;
        };
        for window in WINDOWS {
            let got = answer(record, window);
            checked += 1;
            if got.as_deref() != Some(*want) {
                mismatches.push(format!(
                    "{record:?} with {window} bits\n  go:   {want}\n  rust: {got:?}"
                ));
            }
        }
    }
    let shown: Vec<&str> = mismatches.iter().take(20).map(String::as_str).collect();
    assert!(
        mismatches.is_empty(),
        "{} of {checked} differ:\n{}",
        mismatches.len(),
        shown.join("\n")
    );
    assert!(checked > 10_000, "only {checked} fixtures");
}
