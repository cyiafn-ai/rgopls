//! The tables of Go's own tests of `internal/gover` and `go/version`,
//! and what the `go` command adds for modules.

use std::cmp::Ordering::{self, Equal, Greater, Less};
use std::fmt::Debug;

use super::{compare, from_toolchain, is_toolchain, is_valid, lang, lookup, mod_compare, version};

/// Holds `answer` to each row of `table`: a text and what is wanted
/// for it.
fn agree<T: PartialEq + Debug>(what: &str, table: &[(&str, T)], answer: impl Fn(&str) -> T) {
    for (text, wanted) in table {
        assert_eq!(&answer(text), wanted, "{what} of {text:?}");
    }
}

/// A row with a text that is wanted, as a row with a `String`.
fn owned((text, wanted): (&'static str, &str)) -> (&'static str, String) {
    (text, wanted.to_owned())
}

/// Two versions and their order.
type Pair = (&'static str, &'static str, Ordering);

/// Holds `order` to each row of `table`, both ways around.
fn sorted(what: &str, table: &[Pair], order: impl Fn(&str, &str) -> Ordering) {
    for &(one, other, wanted) in table {
        assert_eq!(order(one, other), wanted, "{what}: {one} and {other}");
        assert_eq!(
            order(other, one),
            wanted.reverse(),
            "{what}: {other} and {one}"
        );
    }
}

#[test]
fn versions_of_a_module_sort_by_its_kind() {
    assert_eq!(mod_compare("go", "1.9", "1.21"), Less);
    assert_eq!(mod_compare("x.y/z", "v1.9.0", "v1.21.0"), Less);
    assert_eq!(mod_compare("x.y/z", "v1.2.0", "v1.2.0-pre"), Greater);
    assert_eq!(mod_compare("toolchain", "go1.21.0", "go1.9"), Greater);
    assert_eq!(mod_compare("toolchain", "1.21.0", "go1.21.0-x"), Equal);
    assert!(is_toolchain("go") && is_toolchain("toolchain") && !is_toolchain("go/ast"));
}

#[test]
fn the_lines_are_found_without_parsing() {
    let table = [
        ("module m\n\ngo 1.21 // why\n", "1.21"),
        ("go 1.22 // why // and why\n", "1.22"),
        ("  go\t1.2rc1  \ngo 1.3\n", "1.2rc1"),
        ("gopher 1\ngo1.2\ngo\n", ""),
        ("go \n", ""),
    ];
    agree(
        "go line",
        &table.map(|(text, wanted)| (text, wanted.to_owned())),
        |text| lookup(text.as_bytes(), "go"),
    );
    let toolchain = "go 1.21\ntoolchainx go1.1\n toolchain go1.22.0-x // why\ntoolchain go1.23.0\n";
    assert_eq!(lookup(toolchain.as_bytes(), "toolchain"), "go1.22.0-x");
}

#[test]
fn versions_sort_as_go_sorts_them() {
    // The table of Go's test of `gover.Compare`. With `go` in front of
    // every version that has a digit it is the table of `version.Compare`.
    let table = [
        ("", "", Equal),
        ("x", "x", Equal),
        ("", "x", Equal),
        ("1", "1.1", Less),
        ("1.5", "1.6", Less),
        ("1.5", "1.10", Less),
        ("1.6", "1.6.1", Less),
        ("1.19", "1.19.0", Equal),
        ("1.19rc1", "1.19", Less),
        ("1.20", "1.20.0", Equal),
        ("1.20rc1", "1.20", Less),
        ("1.21", "1.21.0", Less),
        ("1.21", "1.21rc1", Less),
        ("1.21rc1", "1.21.0", Less),
        ("1.6", "1.19", Less),
        ("1.19", "1.19.1", Less),
        ("1.19rc1", "1.19.1", Less),
        ("1.19rc1", "1.19rc2", Less),
        ("1.19.0", "1.19.1", Less),
        ("1.19rc1", "1.19.0", Less),
        ("1.19alpha3", "1.19beta2", Less),
        ("1.19beta2", "1.19rc1", Less),
        ("1.1", "1.99999999999999998", Less),
        ("1.99999999999999998", "1.99999999999999999", Less),
    ];
    sorted("gover", &table, compare);
    sorted("version", &table, |one, other| {
        version::compare(&format!("go{one}"), &format!("go{other}"))
    });
    assert_eq!(compare("1.27.1", "1.27.0"), Greater, "a later patch");
    assert_eq!(compare("1.21rc2", "1.21rc10"), Less, "a number, not text");
    // What is no version sorts as the empty text does.
    for bad in ["1.21RC1", "1.21rC1", "1.21.x", "1.21rc1x"] {
        assert_eq!(compare(bad, ""), Equal, "{bad}");
    }
}

#[test]
fn names_without_go_in_front_are_no_versions() {
    // The rows of Go's test of `version.Compare` that the table above
    // does not give.
    let table = [
        ("1", "1.1", Equal),
        ("go1", "go1.1", Less),
        ("go1.20", "go1.20.0-bigcorp", Equal),
        ("go1.21", "go1.21.0-bigcorp", Less),
        ("g", "go", Equal),
    ];
    sorted("version", &table, version::compare);
}

#[test]
fn the_language_version_is_the_major_and_the_minor_one() {
    // The tables of Go's tests of `Lang`, and what Go completes.
    let plain = [
        ("1.2rc3", "1.2"),
        ("1.2.3", "1.2"),
        ("1.2", "1.2"),
        ("1", "1"),
        ("1.0", "1"),
        ("1.999testmod", "1.999"),
        ("222", "222.0"),
        ("2.0", "2.0"),
        ("x", ""),
        ("", ""),
    ];
    agree("gover", &plain.map(owned), |text| lang(text).into_owned());
    let named = [
        ("bad", ""),
        ("go1.2rc3", "go1.2"),
        ("go1.2.3", "go1.2"),
        ("go1.2", "go1.2"),
        ("go1", "go1"),
        ("go222", "go222.0"),
        ("go1.999testmod", "go1.999"),
        ("go1.21.3-bigcorp", "go1.21"),
        ("go1.21-x.3", "go1.21"),
        ("go", ""),
        ("g", ""),
        ("", ""),
    ];
    agree("version", &named.map(owned), |text| {
        version::lang(text).into_owned()
    });
}

#[test]
fn a_version_is_valid_when_go_parses_it() {
    // The tables of Go's tests of `IsValid`.
    let plain = [
        ("1.2rc3", true),
        ("1.2.3", true),
        ("1.999testmod", true),
        ("1.600+auto", false),
        ("1.22", true),
        ("1.21.0", true),
        ("1.21rc2", true),
        ("1.21", true),
        ("1.20.0", true),
        ("1.20", true),
        ("1.19", true),
        ("1.3", true),
        ("1.2", true),
        ("1", true),
        ("", false),
    ];
    agree("gover", &plain, is_valid);
    agree("version", &plain, |text| {
        version::is_valid(&format!("go{text}"))
    });
    agree(
        "version",
        &[("", false), ("1.2.3", false), ("go", false)],
        version::is_valid,
    );
}

#[test]
fn a_toolchain_name_gives_its_version() {
    let table = [
        ("go1.2.3", "1.2.3"),
        ("1.2.3", ""),
        ("go1.2.3+bigcorp", ""),
        ("go1.2.3-bigcorp", "1.2.3"),
        ("go1.2.3-bigcorp more text", "1.2.3"),
        ("gccgo-go1.23rc4", ""),
        ("gccgo-go1.23rc4-bigdwarf", ""),
        ("default", ""),
    ];
    agree("toolchain", &table.map(owned), |name| {
        from_toolchain(name).to_owned()
    });
}
