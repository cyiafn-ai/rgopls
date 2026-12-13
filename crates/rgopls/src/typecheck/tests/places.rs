//! Tests of where a finding is: the file of a position, the end gopls
//! gives an error that the checker gave one place, and the units an
//! editor counts in.

use super::{World, found, package};
use crate::metadata::Graph;
use crate::typecheck::Typed;
use crate::typecheck::findings::end_of;
use crate::typecheck::rows::Rows;

/// An error that the checker gives one place ends where gopls ends
/// it: after the token at the place, of which an operator counts for
/// nothing, and what follows up to a byte that may end an operand,
/// unless that byte comes first.
#[test]
fn an_error_at_one_place_ends_after_its_operand() {
    let cases = [
        ("var x string = 1\n", 15, 16),
        ("\treturn y\n}\n", 8, 9),
        ("G()\n", 2, 2),
        ("n.f()\n", 2, 3),
        ("}\n", 0, 1),
        ("return\n\t}\n", 0, 6),
        ("loop:\n", 0, 4),
        ("= \"b\"\n", 2, 5),
        ("x.y.z = 1", 0, 5),
        ("a; b", 1, 1),
        ("a ;b", 1, 1),
        ("a.b/c", 0, 3),
        ("a.b", 0, 1),
        ("/*a\r\n*/ x", 0, 6),
        ("`a\rb`", 0, 4),
        ("ab", 0, 2),
        ("ab", 2, 2),
        ("ab", 3, 3),
    ];
    for (src, start, want) in cases {
        assert_eq!(end_of(src.as_bytes(), start), want, "{src:?} {start}");
    }
}

/// A finding is where the editor counts: in UTF-16 units of its line.
#[test]
fn a_finding_is_placed_in_the_units_of_the_editor() {
    let mut world = World::default();
    let text = concat!(
        "package w\n\nvar é, ü = \"日本\" + 1, \"\u{1F600}\" - é\n\n",
        "func f() { var ö int; _ = \"\u{1F600}\" - ö /* \u{1F600} */; _ = é.ü }\n",
    );
    world.write("file:///w.go", text);
    let graph = Graph::default().with(vec![package("w", "file:///w.go", &[])]);
    let got = found(&mut Typed::default(), &graph, &world, &["w"]);
    let want = [
        "2:11:2:19 invalid operation: \"日本\" + 1 (mismatched types untyped string and untyped int)",
        "4:26:4:34 invalid operation: \"\u{1F600}\" - ö (mismatched types untyped string and int)",
    ];
    assert_eq!(got, [Some(want.map(str::to_owned).to_vec())]);
}

/// A position is in the file whose row holds it, as in Go's
/// `FileSet`: a file of `n` bytes that starts at `b` holds the
/// positions from `b` to `b + n`, and the next file starts one after.
#[test]
fn a_position_is_in_the_file_whose_row_holds_it() {
    let rows = Rows::new(1, [3, 0, 2]);
    let cases = [
        (0, None),
        (1, Some((0, 0))),
        (4, Some((0, 3))),
        (5, Some((1, 0))),
        (6, Some((2, 0))),
        (8, Some((2, 2))),
        (9, None),
    ];
    for (at, found) in cases {
        assert_eq!(rows.locate(at), found, "{at}");
    }
    assert_eq!(
        (rows.start(2), rows.size(2), rows.size(3)),
        (Some(6), Some(2), None)
    );
}
