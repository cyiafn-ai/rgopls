//! The comparison with `go/types` itself, on the packages that
//! `tools/gofixtures` records.

use super::render::answer;

/// Go's answers for the packages of the gate that are written by
/// hand, in two parts, since a file the gate includes may not pass a
/// million bytes: the first 1,200 records and the rest.
const RECORDED: [&[u8]; 2] = [
    include_bytes!("recorded.tsv"),
    include_bytes!("recorded2.tsv"),
];

/// Go's answers for the random packages of the gate, in two halves
/// for the same reason.
const RANDOM: [&[u8]; 2] = [include_bytes!("random.tsv"), include_bytes!("random2.tsv")];

/// How many records of `parts` there are, all of which agree.
fn agreeing(parts: [&[u8]; 2]) -> usize {
    let counts = parts.map(|part| recorded::compare_among(part, observed).unwrap());
    counts.iter().sum()
}

/// The answer for the record `input`: the word `check`, the Go version
/// and one word for each file, as the recorder shortens it.
fn observed(input: &[u8]) -> String {
    let observe = || {
        let input = std::str::from_utf8(input).ok()?;
        let mut words = input.split(' ');
        let version = words.nth(1)?.strip_prefix("v=")?;
        let texts: Option<Vec<Vec<u8>>> = words.map(recorded::unescape).collect();
        Some(match answer(version, texts?) {
            Ok(parts) => parts.map(recorded::shorten).join(" | "),
            Err(unbuilt) => unbuilt,
        })
    };
    observe().unwrap_or_else(|| "no record".to_owned())
}

#[test]
fn the_recorded_packages_agree() {
    let count = agreeing(RECORDED);
    assert!(count > 2000, "{count}");
}

#[test]
fn the_random_packages_agree() {
    assert_eq!(agreeing(RANDOM), 1200);
}

#[test]
fn a_recorded_file_agrees() {
    recorded::compare_file_among("GOCHECK_FIXTURES", observed).unwrap();
}

/// Writes the whole answer for the package of `GOCHECK_ONE`, the
/// escaped sources with spaces between them, to the file that
/// `GOCHECK_OUT` names: what to hold against the recorder's `-run`.
#[test]
fn one_package_in_full() {
    let (Ok(source), Ok(out)) = (std::env::var("GOCHECK_ONE"), std::env::var("GOCHECK_OUT")) else {
        return;
    };
    let version = std::env::var("GOCHECK_VERSION").unwrap_or_default();
    let texts: Vec<Vec<u8>> = source.split(' ').filter_map(recorded::unescape).collect();
    let parts = answer(&version, texts).unwrap_or_else(|unbuilt| [(); 8].map(|()| unbuilt.clone()));
    std::fs::write(out, parts.join("\n--\n")).unwrap();
}
