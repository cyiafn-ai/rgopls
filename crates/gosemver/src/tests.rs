//! The tests of Go's `semver_test.go`, and a comparison with the Go package
//! itself on recorded answers.

use std::cmp::Ordering;
use std::{env, fs};

use gosyntax::literal;

use super::{build, canonical, compare, is_valid, major, major_minor, max, prerelease, sort};

/// Go's table: a string and its canonical form, empty if it is not a
/// version, in ascending order.
const VERSIONS: [(&str, &str); 32] = [
    ("bad", ""),
    ("v1-alpha.beta.gamma", ""),
    ("v1-pre", ""),
    ("v1+meta", ""),
    ("v1-pre+meta", ""),
    ("v1.2-pre", ""),
    ("v1.2+meta", ""),
    ("v1.2-pre+meta", ""),
    ("v1.0.0-alpha", "v1.0.0-alpha"),
    ("v1.0.0-alpha.1", "v1.0.0-alpha.1"),
    ("v1.0.0-alpha.beta", "v1.0.0-alpha.beta"),
    ("v1.0.0-beta", "v1.0.0-beta"),
    ("v1.0.0-beta.2", "v1.0.0-beta.2"),
    ("v1.0.0-beta.11", "v1.0.0-beta.11"),
    ("v1.0.0-rc.1", "v1.0.0-rc.1"),
    ("v1", "v1.0.0"),
    ("v1.0", "v1.0.0"),
    ("v1.0.0", "v1.0.0"),
    ("v1.2", "v1.2.0"),
    ("v1.2.0", "v1.2.0"),
    ("v1.2.3-456", "v1.2.3-456"),
    ("v1.2.3-456.789", "v1.2.3-456.789"),
    ("v1.2.3-456-789", "v1.2.3-456-789"),
    ("v1.2.3-456a", "v1.2.3-456a"),
    ("v1.2.3-pre", "v1.2.3-pre"),
    ("v1.2.3-pre+meta", "v1.2.3-pre"),
    ("v1.2.3-pre.1", "v1.2.3-pre.1"),
    ("v1.2.3-zzz", "v1.2.3-zzz"),
    ("v1.2.3", "v1.2.3"),
    ("v1.2.3+meta", "v1.2.3"),
    ("v1.2.3+meta-pre", "v1.2.3"),
    ("v1.2.3+meta-pre.sha.256a", "v1.2.3"),
];

/// The table sorted, from Go's `TestSort`: strings that are not versions
/// first, as text, and versions that compare equal as text too.
const SORTED: [&str; 32] = [
    "bad",
    "v1+meta",
    "v1-alpha.beta.gamma",
    "v1-pre",
    "v1-pre+meta",
    "v1.2+meta",
    "v1.2-pre",
    "v1.2-pre+meta",
    "v1.0.0-alpha",
    "v1.0.0-alpha.1",
    "v1.0.0-alpha.beta",
    "v1.0.0-beta",
    "v1.0.0-beta.2",
    "v1.0.0-beta.11",
    "v1.0.0-rc.1",
    "v1",
    "v1.0",
    "v1.0.0",
    "v1.2",
    "v1.2.0",
    "v1.2.3-456",
    "v1.2.3-456.789",
    "v1.2.3-456-789",
    "v1.2.3-456a",
    "v1.2.3-pre",
    "v1.2.3-pre+meta",
    "v1.2.3-pre.1",
    "v1.2.3-zzz",
    "v1.2.3",
    "v1.2.3+meta",
    "v1.2.3+meta-pre",
    "v1.2.3+meta-pre.sha.256a",
];

/// `text` up to the first `mark`.
fn before(text: &str, mark: char) -> &str {
    text.split(mark).next().unwrap()
}

#[test]
fn a_version_is_valid_and_has_the_canonical_form_of_the_table() {
    for (version, want) in VERSIONS {
        assert_eq!(is_valid(version), !want.is_empty(), "is_valid({version})");
        assert_eq!(canonical(version), want, "canonical({version})");
    }
}

#[test]
fn the_parts_of_a_version_are_cut_from_it() {
    for (version, full) in VERSIONS {
        let valid = !full.is_empty();
        // Each part worked out from the table, as Go's tests do.
        let want_major = if valid { before(full, '.') } else { "" };
        let release = before(before(version, '+'), '-');
        let want_minor = match release.matches('.').count() {
            _ if !valid => String::new(),
            0 => format!("{release}.0"),
            1 => release.to_owned(),
            _ => release.rsplit_once('.').unwrap().0.to_owned(),
        };
        let from = |text: &'static str, mark| text.find(mark).map_or("", |at| text.split_at(at).1);
        let want_build = if valid { from(version, '+') } else { "" };
        assert_eq!(major(version), want_major, "major({version})");
        assert_eq!(major_minor(version), want_minor, "major_minor({version})");
        assert_eq!(
            prerelease(version),
            from(full, '-'),
            "prerelease({version})"
        );
        assert_eq!(build(version), want_build, "build({version})");
    }
}

#[test]
fn versions_compare_in_the_order_of_the_table() {
    for (index, (one, full)) in VERSIONS.iter().enumerate() {
        for (other_index, (other, other_full)) in VERSIONS.iter().enumerate() {
            let want = if full == other_full {
                Ordering::Equal
            } else {
                index.cmp(&other_index)
            };
            assert_eq!(compare(one, other), want, "compare({one}, {other})");
            let later = if want.is_gt() { full } else { other_full };
            assert_eq!(max(one, other), *later, "max({one}, {other})");
        }
    }
}

#[test]
fn sorting_does_not_depend_on_the_order_before() {
    let mut forward = VERSIONS.map(|(version, _)| version);
    let mut backward = forward;
    backward.reverse();
    let mut interleaved: Vec<String> = Vec::new();
    for pair in forward.chunks(2) {
        interleaved.extend(pair.iter().rev().map(|&version| version.to_owned()));
    }
    sort(&mut forward);
    sort(&mut backward);
    sort(&mut interleaved);
    assert_eq!(forward, SORTED, "from the table's order");
    assert_eq!(backward, SORTED, "from the reverse");
    assert_eq!(interleaved, SORTED, "from pairs swapped, as owned strings");
}

#[test]
fn numbers_and_names_have_the_rules_of_the_specification() {
    let invalid = [
        "",
        "v",
        "1.2.3",
        "V1.2.3",
        "v01.2.3",
        "v1.02.3",
        "v1.2.03",
        "v1.2.3-",
        "v1.2.3-a..b",
        "v1.2.3-01",
        "v1.2.3+",
        "v1.2.3+a+b",
        "v1.2.3-é",
        "v1.2.3 ",
        "v1.2.3.4",
        "v-1",
        "v1.",
        "vé",
    ];
    for version in invalid {
        assert!(!is_valid(version), "{version:?}");
        assert_eq!(compare(version, "bad"), Ordering::Equal, "{version:?}");
    }
    let valid = [
        "v0",
        "v0.0.0",
        "v10.20.30",
        "v1.2.3-0",
        "v1.2.3-0a",
        "v1.2.3+01",
        "v1.2.3--",
    ];
    for version in valid {
        assert!(is_valid(version), "{version:?}");
    }
    assert!(compare("v1.2.3-9", "v1.2.3-10").is_lt(), "numbers by value");
    assert!(
        compare("v1.2.3-10", "v1.2.3-9a").is_lt(),
        "a number before a name"
    );
    assert!(compare("v9.0.0", "v10.0.0").is_lt(), "long numbers");
    assert!(
        compare("v1.2.3-a", "v1.2.3-a.0").is_lt(),
        "fewer names first"
    );
}

/// What the crate answers for one fixture line: a kind, then quoted
/// strings.
fn answer(fields: &[&str]) -> Option<String> {
    let unquote = |index: usize| {
        let field = fields.get(index)?;
        let bytes = literal::unquote_bytes(field.as_bytes()).ok()?;
        String::from_utf8(bytes.into_owned()).ok()
    };
    let one = unquote(1)?;
    let answer = match *fields.first()? {
        "one" => {
            let parts = [
                &*canonical(&one),
                major(&one),
                &*major_minor(&one),
                prerelease(&one),
                build(&one),
            ];
            format!("{} {}", is_valid(&one), parts.map(literal::quote).join(" "))
        }
        "two" => {
            let other = unquote(2)?;
            let order = compare(&one, &other);
            let sign = ["-1", "0", "1"][usize::from(order.is_ge()) + usize::from(order.is_gt())];
            format!("{sign} {}", literal::quote(&max(&one, &other)))
        }
        _ => return None,
    };
    Some(answer)
}

#[test]
fn answers_agree_with_go_on_recorded_fixtures() {
    let Ok(path) = env::var("GOSEMVER_FIXTURES") else {
        return;
    };
    let fixtures = fs::read_to_string(path).unwrap();
    let mut checked = 0;
    for line in fixtures.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let (want, record) = fields.split_last().unwrap();
        assert_eq!(answer(record).as_deref(), Some(*want), "{record:?}");
        checked += 1;
    }
    assert!(checked > 10_000, "only {checked} fixtures");
}
