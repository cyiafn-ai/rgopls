//! The comparison with `go/types` itself, on the packages that
//! `tools/gofixtures` records.

use super::loading::{answer, groups};

/// Go's answers for the packages of the gate that are written by
/// hand, in four parts, since a file the gate includes may not pass
/// a million bytes: the first 1,200 records, the next 800, the next
/// 600 and the rest.
const RECORDED: [&[u8]; 4] = [
    include_bytes!("recorded.tsv"),
    include_bytes!("recorded2.tsv"),
    include_bytes!("recorded3.tsv"),
    include_bytes!("recorded4.tsv"),
];

/// Go's answers for the random packages of the gate, in three parts
/// of 400 for the same reason.
const RANDOM: [&[u8]; 3] = [
    include_bytes!("random.tsv"),
    include_bytes!("random2.tsv"),
    include_bytes!("random3.tsv"),
];

/// The packages by hand at the newest version and 400 random ones,
/// recorded with function bodies left out.
const BODILESS_RECORDED: [&[u8]; 3] = [
    include_bytes!("bodiless.tsv"),
    include_bytes!("bodiless2.tsv"),
    include_bytes!("bodiless3.tsv"),
];

/// How many records of `parts` there are, all of which agree.
fn agreeing(parts: &[&[u8]]) -> usize {
    let counts = parts
        .iter()
        .map(|part| recorded::compare_among(part, observed).unwrap());
    counts.sum()
}

/// The word of a record after the Go version that says that function
/// bodies are not checked, as the recorder's `-nobodies` writes it.
const BODILESS: &str = "nobodies";

/// The answer for the record `input`: the word `check`, the Go version,
/// [`BODILESS`] if bodies are not checked, and one word for each file,
/// as the recorder shortens it.
fn observed(input: &[u8]) -> String {
    let observe = || {
        let input = std::str::from_utf8(input).ok()?;
        let mut words = input.split(' ').peekable();
        let version = words.nth(1)?.strip_prefix("v=")?;
        let bodiless = words.next_if_eq(&BODILESS).is_some();
        Some(match answer((version, bodiless), &groups(words)?) {
            Ok(parts) => parts.map(recorded::shorten).join(" | "),
            Err(unbuilt) => unbuilt,
        })
    };
    observe().unwrap_or_else(|| "no record".to_owned())
}

#[test]
fn the_recorded_packages_agree() {
    let count = agreeing(&RECORDED);
    assert!(count > 3000, "{count}");
}

#[test]
fn the_random_packages_agree() {
    assert_eq!(agreeing(&RANDOM), 1200);
}

#[test]
fn the_packages_without_bodies_agree() {
    assert_eq!(agreeing(&BODILESS_RECORDED), 2038);
}

#[test]
fn a_recorded_file_agrees() {
    recorded::compare_file_among("GOCHECK_FIXTURES", observed).unwrap();
}

/// Writes the whole answer for the package of `GOCHECK_ONE`, the
/// words of a record after the Go version, to the file that
/// `GOCHECK_OUT` names: what to hold against the recorder's `-run`.
#[test]
fn one_package_in_full() {
    let (Ok(source), Ok(out)) = (std::env::var("GOCHECK_ONE"), std::env::var("GOCHECK_OUT")) else {
        return;
    };
    let version = std::env::var("GOCHECK_VERSION").unwrap_or_default();
    let mut words = source.split(' ').peekable();
    let bodiless = words.next_if_eq(&BODILESS).is_some();
    let groups = groups(words).unwrap();
    let parts = answer((&version, bodiless), &groups)
        .unwrap_or_else(|unbuilt| [(); 9].map(|()| unbuilt.clone()));
    std::fs::write(out, parts.join("\n--\n")).unwrap();
}
