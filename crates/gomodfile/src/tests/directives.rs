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

/// `go.mod` files of a main module with `retract` directives, and what
/// the `go` command of Go 1.27 says of each when it reads the file for
/// a build: its words after `go: errors parsing go.mod:`, or nothing.
/// They are the recorded answers of `crates/golist` for its seeds.
const RETRACTED: [[&str; 2]; 13] = [
    ["module example.com/m\n\ngo 1.27\n\nretract v1.0.0\n", ""],
    [
        "module example.com/m\n\ngo 1.27\n\nretract v2.0.0\n",
        "go.mod:5: retract example.com/m: version \"v2.0.0\" invalid: should be v0 or v1, not v2",
    ],
    [
        "module example.com/m\n\nretract (\n\tv1.0.0\n\t[v1.1.0, v3.0.0] // why\n\t[v2.0.0, v2.1.0]\n)\n",
        "go.mod:5:2: retract example.com/m: version \"v3.0.0\" invalid: should be v0 or v1, not v3\n\
         go.mod:6:2: retract example.com/m: version \"v2.0.0\" invalid: should be v0 or v1, not v2",
    ],
    [
        "go 1.27\n\nretract v1.0.0\n\nretract v1.1.0\n",
        "go.mod:3: no module directive found, so retract cannot be used",
    ],
    [
        "module example.com/m/v1\n\nretract v1.0.0\n",
        "go.mod:3: retract example.com/m/v1: version \"v1.0.0\" invalid: malformed module path \"example.com/m/v1\"",
    ],
    [
        "module example.com/m/v2\n\nretract [v2.0.0, v2.1.0]\n\nretract v2.3.0+incompatible\n",
        "",
    ],
    [
        "module example.com/m/v2\n\nretract v1.0.0\n\nrequire example.com/x v2.0.0\n",
        "go.mod:5: require example.com/x: version \"v2.0.0\" invalid: should be v0 or v1, not v2\n\
         go.mod:3: retract example.com/m/v2: version \"v1.0.0\" invalid: should be v2, not v1",
    ],
    [
        "retract v2.0.0\n\nmodule example.com/m\n",
        "go.mod:1: retract example.com/m: version \"v2.0.0\" invalid: should be v0 or v1, not v2",
    ],
    [
        "module example.com/m\n\nretract v1.2\n\nretract [v1.0.0, latest]\n",
        "",
    ],
    [
        "module gopkg.in/m.v2\n\nretract v2.0.0-gopkgin-v3.1.0\n",
        "go.mod:3: retract gopkg.in/m.v2: version \"v3.1.0\" invalid: should be v2, not v3",
    ],
    [
        "module gopkg.in/m.v2\n\nretract v2.0.0-gopkgin-v2.1.0\n",
        "",
    ],
    [
        "module example.com/m\n\nretract v2.0.0-gopkgin-v1.1.0\n",
        "go.mod:3: retract example.com/m: version \"v2.0.0-gopkgin-v1.1.0\" invalid: should be \
         v0 or v1, not v2",
    ],
    [
        "module gopkg.in/m\n\nretract v2.0.0-gopkgin-v1.1.0\n",
        "go.mod:3: retract gopkg.in/m: version \"v1.1.0\" invalid: malformed module path \
         \"gopkg.in/m\"",
    ],
];

#[test]
fn the_retractions_of_a_main_module_are_held_to_its_path() {
    for [text, want] in RETRACTED {
        let read = File::parse_main("go.mod", text.as_bytes());
        let said = read.map_or_else(|errors| errors.to_string(), |_| String::new());
        assert_eq!(said, want, "{text:?}");
    }
}

/// `go.mod` files of a main module whose `require`, `exclude` or
/// `replace` lines have versions that the version fixer of the `go`
/// command looks at, and what the `go` command of Go 1.27 says of each,
/// as [`RETRACTED`] has it. They are the recorded answers of
/// `crates/golist` for its seeds.
const FIXED: [[&str; 2]; 12] = [
    [
        "module gopkg.in/m\n\ngo 1.27\n\nexclude gopkg.in/m v2.0.0\n",
        "go.mod:5: exclude gopkg.in/m: version \"v2.0.0\" invalid: malformed module path \
         \"gopkg.in/m\"",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nrequire x.y/z/v1 bad\n",
        "go.mod:5: require x.y/z/v1: version \"bad\" invalid: malformed module path \"x.y/z/v1\"",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nrequire gopkg.in/x.v2 v2.0.0-gopkgin-v3.0.0\n",
        "go.mod:5: require gopkg.in/x.v2: version \"v3.0.0\" invalid: should be v2, not v3",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nrequire gopkg.in/x v2.0.0-gopkgin-v3.0.0\n",
        "go.mod:5: require gopkg.in/x: version \"v3.0.0\" invalid: malformed module path \
         \"gopkg.in/x\"",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nrequire gopkg.in/x.v2 v2.0.0-gopkgin-v2.1.0\n",
        "",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace a.b/c => x.y/z/v1 v1.0.0\n",
        "go.mod:5: replace x.y/z/v1: version \"v1.0.0\" invalid: malformed module path \
         \"x.y/z/v1\"",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace a.b/c => x.y/z/v2 v1.0.0\n",
        "go.mod:5: replace x.y/z/v2: version \"v1.0.0\" invalid: should be v2, not v1",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace a.b/c => ../d v2.0.0\n",
        "go.mod:5: replace ../d: version \"v2.0.0\" invalid: should be v0 or v1, not v2",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace a.b/c => ./d/v1 v1.0.0\n",
        "go.mod:5: replace ./d/v1: version \"v1.0.0\" invalid: malformed module path \"./d/v1\"",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace gopkg.in/c.v1 v2.0.0-gopkgin-v1.0.0 => ../d\n",
        "",
    ],
    [
        "module example.com/m\n\ngo 1.27\n\nreplace x.y/z/v1 v1.0.0 => ../d\n",
        "go.mod:5: replace x.y/z/v1: invalid module path",
    ],
    [
        "module example.com/m\n\ngo 1.28x\n\nrequire x.y/z/v1 v1.0.0\n",
        "go.mod:3: invalid go version '1.28x': must match format 1.23.0\n\
         go.mod:5: require x.y/z/v1: version \"v1.0.0\" invalid: malformed module path \
         \"x.y/z/v1\"",
    ],
];

#[test]
fn the_versions_of_a_main_module_pass_the_version_fixer() {
    for [text, want] in FIXED {
        let read = File::parse_main("go.mod", text.as_bytes());
        let said = read.map_or_else(|errors| errors.to_string(), |_| String::new());
        assert_eq!(said, want, "{text:?}");
    }
}

#[test]
fn the_version_fixer_takes_the_version_after_gopkgin() {
    let text = "module m\n\nrequire gopkg.in/x.v2 v2.0.0-gopkgin-v2.1.0\n";
    let file = File::parse_main("go.mod", text.as_bytes()).unwrap();
    let version = file
        .requires
        .first()
        .map(|require| file.syntax.text(require.module.version));
    assert_eq!(version, Some(&b"v2.1.0"[..]));
    let file = File::parse("go.mod", text.as_bytes()).unwrap();
    let version = file
        .requires
        .first()
        .map(|require| file.syntax.text(require.module.version));
    assert_eq!(version, Some(&b"v2.0.0-gopkgin-v2.1.0"[..]));
}

#[test]
fn a_retraction_that_is_not_written_in_full_is_asked_about() {
    for (line, want) in [
        ("retract v1.0.0", false),
        ("retract [v1.0.0, v1.2.3-pre]", false),
        ("retract v2.0.0+incompatible", false),
        ("retract v1.2", true),
        ("retract [v1.0.0, latest]", true),
        ("retract [v1, v1.0.0]", true),
        ("retract v1.0.0+meta", true),
        ("go 1.27", false),
    ] {
        let text = format!("module example.com/m\n\n{line}\n");
        let file = File::parse_main("go.mod", text.as_bytes()).unwrap();
        assert_eq!(file.asks_about_retract(), want, "{line}");
    }
    for (line, want) in [
        ("retract v1.0.0-gopkgin-v1.2.3", false),
        ("retract v1.0.0-gopkgin-v1.2", true),
        ("retract [v1.0.0, v1.0.0-gopkgin-]", true),
    ] {
        let text = format!("module gopkg.in/m.v1\n\n{line}\n");
        let file = File::parse_main("go.mod", text.as_bytes()).unwrap();
        assert_eq!(file.asks_about_retract(), want, "{line}");
    }
}
