//! Go's tests of `go/format` that format a source text.

use std::path::Path;

use super::{THIRD_PARTY, limited};
use crate::source;

/// Go's `tests`: what `format.Source` leaves as it is. A text after
/// `ERROR` does not parse.
const TESTS: [&str; 32] = [
    // Lists of declarations.
    "import \"go/format\"",
    "var x int",
    "var x int\n\ntype T struct{}",
    // Lists of statements.
    "x := 0",
    "f(a, b, c)\nvar x int = f(1, 2, 3)",
    // Indentation, and space before and after.
    "\tx := 0\n\tgo f()",
    "\tx := 0\n\tgo f()\n\n\n",
    "\n\t\t\n\n\tx := 0\n\tgo f()\n\n\n",
    "\n\t\t\n\n\t\t\tx := 0\n\t\t\tgo f()\n\n\n",
    // Nothing is added to or taken from the lines of a raw string.
    "\n\t\t\n\n\t\t\tx := 0\n\t\t\tconst s = `\nfoo\n`\n\n\n",
    "\n\t\t\n\n\t\t\tx := 0\n\t\t\tconst s = `\n\t\tfoo\n`\n\n\n",
    // Comments.
    "/* Comment */",
    "\t/* Comment */ ",
    "\n/* Comment */ ",
    "i := 5 /* Comment */",
    "\ta()\n//line :1",
    "\t//xxx\n\ta()\n//line :2",
    "\ta() //line :1\n\tb()\n",
    "x := 0\n//line :1\n//line :2",
    // White space alone.
    "",
    " ",
    "\t",
    "\t\t",
    "\n",
    "\n\n",
    "\t\n",
    // Programs with a mistake.
    "ERROR1 + 2 +",
    "ERRORx :=  0",
    // Build comments.
    "// copyright\n\n//go:build x\n\npackage p\n",
    "// copyright\n\n//go:build x\n// +build x\n\npackage p\n",
    // Not in Go's table: declarations with space around them.
    "\timport \"go/format\"\n",
    "\n\tvar x int ",
];

fn formatted(src: &str) -> Option<String> {
    let src = src.to_owned();
    limited(move || source(src.as_bytes()))
        .ok()
        .map(|out| String::from_utf8(out).unwrap())
}

#[test]
fn source_formats_its_own_test_file() {
    let path = Path::new(THIRD_PARTY).join("go/format/format_test.go");
    let src = std::fs::read_to_string(path).unwrap();
    assert_eq!(formatted(&src).as_deref(), Some(src.as_str()));
}

#[test]
fn partial() {
    for src in TESTS {
        if let Some(wrong) = src.strip_prefix("ERROR") {
            let result = formatted(wrong);
            assert_ne!(result.as_deref(), Some(wrong), "{wrong}");
        } else {
            assert_eq!(formatted(src).as_deref(), Some(src), "{src}");
        }
    }
}
