//! Go's `TestFiles`: each input of the test data gives its golden file.

use super::{format, testdata};
use crate::{Config, Mode};

/// Whether a golden file is formatted to itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    Same,
    Unchecked,
}

/// A source file, its golden file, the mode that gives one from the
/// other, and whether the golden file stays as it is.
type Row = (&'static str, &'static str, Mode, Again);

/// Go's `data`, without the two rows that print only exported names
/// with `ast.FileExports`, which is not ported.
const DATA: [Row; 20] = [
    ("empty.input", "empty.golden", Mode::NONE, Again::Same),
    (
        "comments.input",
        "comments.golden",
        Mode::NONE,
        Again::Unchecked,
    ),
    (
        "comments2.input",
        "comments2.golden",
        Mode::NONE,
        Again::Same,
    ),
    (
        "alignment.input",
        "alignment.golden",
        Mode::NONE,
        Again::Same,
    ),
    (
        "linebreaks.input",
        "linebreaks.golden",
        Mode::NONE,
        Again::Same,
    ),
    (
        "expressions.input",
        "expressions.golden",
        Mode::NONE,
        Again::Same,
    ),
    (
        "expressions.input",
        "expressions.raw",
        Mode::RAW_FORMAT,
        Again::Same,
    ),
    (
        "declarations.input",
        "declarations.golden",
        Mode::NONE,
        Again::Unchecked,
    ),
    (
        "statements.input",
        "statements.golden",
        Mode::NONE,
        Again::Unchecked,
    ),
    ("slow.input", "slow.golden", Mode::NONE, Again::Same),
    (
        "go2numbers.input",
        "go2numbers.golden",
        Mode::NONE,
        Again::Same,
    ),
    (
        "go2numbers.input",
        "go2numbers.norm",
        Mode::NORMALIZE_NUMBERS,
        Again::Same,
    ),
    ("generics.input", "generics.golden", Mode::NONE, Again::Same),
    ("gobuild1.input", "gobuild1.golden", Mode::NONE, Again::Same),
    ("gobuild2.input", "gobuild2.golden", Mode::NONE, Again::Same),
    ("gobuild3.input", "gobuild3.golden", Mode::NONE, Again::Same),
    ("gobuild4.input", "gobuild4.golden", Mode::NONE, Again::Same),
    ("gobuild5.input", "gobuild5.golden", Mode::NONE, Again::Same),
    ("gobuild6.input", "gobuild6.golden", Mode::NONE, Again::Same),
    ("gobuild7.input", "gobuild7.golden", Mode::NONE, Again::Same),
];

/// The first line that differs between `got` and `want`.
fn difference(got: &[u8], want: &[u8]) -> Option<String> {
    let mut lines = got
        .split(|&byte| byte == b'\n')
        .zip(want.split(|&byte| byte == b'\n'));
    let at = lines.position(|(a, b)| a != b);
    let line = |text: &[u8], at: usize| {
        let line = text
            .split(|&byte| byte == b'\n')
            .nth(at)
            .unwrap_or_default();
        String::from_utf8_lossy(line).into_owned()
    };
    match at {
        Some(at) => Some(format!(
            "line {}:\n got {}\nwant {}",
            at + 1,
            line(got, at),
            line(want, at)
        )),
        None if got.len() == want.len() => None,
        None => Some(format!("{} bytes, want {}", got.len(), want.len())),
    }
}

#[test]
fn files() {
    let mut failures = Vec::new();
    for (source, golden, mode, again) in DATA {
        let config = Config {
            mode,
            ..Config::DEFAULT
        };
        let want = testdata(golden);
        let got = format(&testdata(source), config).unwrap();
        if let Some(diff) = difference(&got, &want) {
            failures.push(format!("{source} to {golden}: {diff}"));
        } else if again == Again::Same {
            let twice = format(&want, config).unwrap();
            if let Some(diff) = difference(&twice, &want) {
                failures.push(format!("{golden} again: {diff}"));
            }
        }
    }
    assert_eq!(failures, Vec::<String>::new());
}
