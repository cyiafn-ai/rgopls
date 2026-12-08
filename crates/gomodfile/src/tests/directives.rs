//! Go's tests of what `Parse` reads: `TestParseVersions`,
//! `TestRetractRationale` and `TestModuleDeprecated`.

use super::super::File;

/// Go's `retractRationaleTests`: a file with one `retract` directive, and
/// its rationale.
const RATIONALES: [[&str; 2]; 7] = [
    ["module m\n\t\tretract v1.0.0", ""],
    [
        "module m\n\t\t//   prefix\n\t\tretract v1.0.0\n\t\t",
        "prefix",
    ],
    [
        "module m\n\t\t//  one\n\t\t//\n\t\t//     two\n\t\t//\n\t\t// three\n\t\tretract v1.0.0",
        "one\n\ntwo\n\nthree",
    ],
    ["module m\n\t\tretract v1.0.0 // suffix\n\t\t", "suffix"],
    [
        "module m\n\t\t// prefix\n\t\tretract v1.0.0 // suffix\n\t\t",
        "prefix\nsuffix",
    ],
    [
        "// block\n\t\tretract (\n\t\t\tv1.0.0\n\t\t)\n\t\t",
        "block",
    ],
    [
        "// block\n\t\tretract (\n\t\t\t// line\n\t\t\tv1.0.0\n\t\t)\n\t\t",
        "line",
    ],
];

/// Go's `moduleDeprecatedTests`: a file, and why its module is deprecated.
const DEPRECATED: [[&str; 2]; 16] = [
    ["module m", ""],
    ["// yo\n\t\tmodule m", ""],
    ["//Deprecated\n\t\tmodule m", ""],
    ["//Deprecated:blah\n\t\tmodule m", "blah"],
    ["// Deprecated: blah\n\t\tmodule m", "blah"],
    ["// deprecated: blah\n\t\tmodule m", ""],
    ["// Deprecated: one\n\t\t// two\n\t\tmodule m", "one\ntwo"],
    [
        "// some other comment\n\t\t// Deprecated: blah\n\t\tmodule m",
        "",
    ],
    ["// module m is Deprecated: blah\n\t\tmodule m", ""],
    [
        "// Deprecated: a\n\t\t// Deprecated: b\n\t\tmodule m",
        "a\nDeprecated: b",
    ],
    [
        "// Deprecated: a\n\t\t// b\n\t\t//\n\t\t// c\n\t\tmodule m",
        "a\nb",
    ],
    [
        "// Deprecated: the next line has a space\n\t\t//\n\t\t// c\n\t\tmodule m",
        "the next line has a space",
    ],
    ["module m // Deprecated: blah", "blah"],
    [
        "// some other comment\n\t\tmodule m // Deprecated: blah",
        "",
    ],
    [
        "// some other comment\n\t\t//\n\t\tmodule m // Deprecated: blah",
        "blah",
    ],
    ["// Deprecated: blah\n\t\tmodule (\n\t\t\tm\n\t\t)", "blah"],
];

/// From Go's `TestParseVersions`: files that `Parse` reads.
const SOUND: [&str; 11] = [
    "module m\ngo 1.22\n",
    "module m\ngo 1.22.333",
    "module m\ngo 1.2rc1\n",
    "module m\ngo 1.2.3\n",
    "module m\ngo 1.2rc1\n",
    "module m\ngo 1.2beta1\n",
    "module m\ntoolchain go1.2\n",
    "module m\ntoolchain go1.2.3\n",
    "module m\ntoolchain go1.2rc1\n",
    "module m\ntoolchain go1.2rc1-gccgo\n",
    "module m\ntoolchain default\n",
];

/// From Go's `TestParseVersions`: files that `Parse` refuses. Go's lax
/// mode, which reads some of them, is not ported.
const UNSOUND: [&str; 11] = [
    "module m\ngo \n",
    "module m\ngo 1\n",
    "module m\ngo v1.2\n",
    "module m\ngo 1.2 3.4\n",
    "module m\ngo 1.2.beta1\n",
    "module m\ngo v1.2.3\n",
    "module m\ngo v1.2rc1\n",
    "module m\ngo v1.2beta1\n",
    "module m\ngo v1.2.beta1\n",
    "module m\ngo v1.2\n",
    "module m\ntoolchain inconceivable!\n",
];

#[test]
fn go_and_toolchain_lines_have_the_forms_go_accepts() {
    for text in SOUND {
        let read = File::parse("go.mod", text.as_bytes());
        assert!(read.is_ok(), "{text:?}: {read:?}");
    }
    for text in UNSOUND {
        let read = File::parse("go.mod", text.as_bytes());
        assert!(read.is_err(), "{text:?}");
    }
}

#[test]
fn the_rationale_of_a_retraction_is_its_comments() {
    for [text, want] in RATIONALES {
        let file = File::parse("in", text.as_bytes()).unwrap();
        let [retract] = file.retracts.as_slice() else {
            panic!("{text:?}: {} retract directives", file.retracts.len());
        };
        let rationale = file.comment(retract.syntax);
        assert_eq!(rationale, want.as_bytes(), "{text:?}");
    }
}

#[test]
fn a_module_is_deprecated_by_a_paragraph_of_its_comments() {
    for [text, want] in DEPRECATED {
        let file = File::parse("in", text.as_bytes()).unwrap();
        let deprecated = file.deprecated();
        assert_eq!(deprecated, want.as_bytes(), "{text:?}");
    }
}
