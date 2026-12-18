//! The matchers against what Go's answered, recorded by
//! `tools/gofixtures`.

use std::fmt::Write as _;

use crate::{Matcher, SymbolMatcher, best_match};

/// Go's answers for the seeds of `tools/gofixtures`.
const SEEDS: &[u8] = include_bytes!("fuzzed.tsv");

/// What the matcher of a record says, in the words of the recorder:
/// a kind, a pattern and candidates, one a line.
fn answer(input: &[u8]) -> String {
    let input = str::from_utf8(input).unwrap_or_default();
    let mut parts = input.splitn(3, '\t');
    let (kind, pattern) = (parts.next().unwrap(), parts.next().unwrap());
    let candidates: Vec<&str> = parts.next().unwrap_or_default().split('\n').collect();
    let mut out = String::new();
    match kind {
        "M" => {
            let mut matcher = Matcher::new(pattern);
            for candidate in candidates {
                let score = matcher.score(candidate);
                write!(out, "{:08x}", score.to_bits()).unwrap();
                for at in matcher.matched_ranges() {
                    write!(out, " {at}").unwrap();
                }
                out.push('\n');
            }
        }
        "S" => {
            let mut matcher = SymbolMatcher::new(pattern);
            for candidate in candidates {
                let chunks: Vec<&str> = candidate.split('\x1f').collect();
                match matcher.score_chunks(&chunks) {
                    Some((start, score)) => writeln!(out, "{start} {:016x}", score.to_bits()),
                    None => writeln!(out, "-1"),
                }
                .unwrap();
            }
        }
        _ => out.push_str(best_match(pattern, &candidates)),
    }
    out
}

#[test]
fn the_seeds_score_as_go_scores_them() {
    assert_eq!(recorded::compare(SEEDS, answer), Ok(3_000));
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("GOFUZZY_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}

#[test]
fn a_prefix_scores_high_and_a_scattered_match_low() {
    let mut matcher = Matcher::new("abc");
    assert!((matcher.score("abc") - 1.0).abs() < f32::EPSILON);
    let prefix = matcher.score("abcdef");
    assert_eq!(matcher.matched_ranges(), [0, 3]);
    let scattered = matcher.score("xaxbxc");
    assert!(prefix > scattered, "{prefix} {scattered}");
    assert!(Matcher::new("").score("anything") > 0.0);
    assert!(SymbolMatcher::new("").score_chunks(&["a"]).is_none());
    assert_eq!(best_match("fmt", &["fnt", "fmtx", "x"]), "fmtx");
}
