//! Go's printer tests that print a file of a source text. The others
//! print a tree that the test builds or changes by hand, or one node of
//! a file, and are not ported: this printer takes the file of a parsed
//! source.

use super::format;
use crate::Config;

fn printed(src: &str) -> String {
    String::from_utf8(format(src.as_bytes(), Config::DEFAULT).unwrap()).unwrap()
}

#[test]
fn line_comments() {
    let src = "// comment 1\n\t// comment 2\n\t// comment 3\n\tpackage main\n\t";
    let lines = printed(src).matches('\n').count();
    assert!(lines >= 3, "{lines} lines");
}

#[test]
fn issue_52605() {
    let orig = "
package p

// Doc
//
type T struct {
// This is not
//	a doc comment.
X int
}
";
    let want = "package p

// Doc
type T struct {
	// This is not
	//	a doc comment.
	X int
}
";
    assert_eq!(printed(orig), want);
}

/// A return statement with composite literals of several lines gets no
/// second level of indentation.
#[test]
fn issue_7195() {
    let src = "package p
type T struct{ x int }
func _() (T, *T) {
	return T{
			x: 1,
		}, &T{
			x: 2,
		}
}
";
    let want = "package p

type T struct{ x int }

func _() (T, *T) {
	return T{
		x: 1,
	}, &T{
		x: 2,
	}
}
";
    assert_eq!(printed(src), want);
}
