//! The order of the values of the variables, as a caller reads it.

use gosyntax::parser::{Mode, Parsed, parse_file};
use gotypes::{Store, expr_string, name};

use crate::{Config, Source, check};

/// A step: the names of its variables, the file of its value and
/// the text of the value.
type Step = (String, usize, String);

/// The steps of the order for the package of the files `texts`, and
/// with them how many steps the order says it has and whether it says
/// it is empty.
fn steps(texts: &[&str]) -> (Vec<Step>, usize, bool) {
    let parsed: Vec<Parsed> = texts
        .iter()
        .map(|text| parse_file(text.as_bytes(), Mode::ALL_ERRORS))
        .collect();
    let sources: Vec<Source<'_>> = texts
        .iter()
        .zip(&parsed)
        .map(|(text, parsed)| Source {
            name: "a.go",
            src: text.as_bytes(),
            parsed,
        })
        .collect();
    let mut store = Store::new();
    let checked = check(&mut store, &Config::default(), "p", &sources).unwrap();
    let order = &checked.init_order;
    let steps = order.iter().map(|step| {
        let names: Vec<&str> = step.lhs.iter().map(|&obj| name(&store, obj)).collect();
        let source = sources[step.file];
        let value = expr_string(&source.parsed.tree, source.src, Some(step.rhs));
        (names.join(" "), step.file, value)
    });
    (steps.collect(), order.len(), order.is_empty())
}

#[test]
fn a_value_comes_after_the_values_it_refers_to() {
    let first = "package p\n\nvar a = b + 1\nvar c, d = 1, 2\nvar e int\n";
    let second = "package p\n\nconst k = 3\nvar b = d * k\n";
    let (steps, len, empty) = steps(&[first, second]);
    let step = |names: &str, file, value: &str| (names.to_owned(), file, value.to_owned());
    assert_eq!(
        steps,
        [
            step("c", 0, "1"),
            step("d", 0, "2"),
            step("b", 1, "d * k"),
            step("a", 0, "b + 1"),
        ]
    );
    assert_eq!((len, empty), (4, false));
}

#[test]
fn variables_that_share_a_value_are_one_step() {
    let (steps, len, empty) = steps(&["package p\n\nvar a, b, c = 1 + 2\n"]);
    assert_eq!(steps, [("a b c".to_owned(), 0, "1 + 2".to_owned())]);
    assert_eq!((len, empty), (1, false));
}

#[test]
fn a_package_without_values_has_no_order() {
    let (steps, len, empty) = steps(&["package p\n\nconst k = 3\nvar e int\n"]);
    assert_eq!((steps, len, empty), (Vec::new(), 0, true));
}
