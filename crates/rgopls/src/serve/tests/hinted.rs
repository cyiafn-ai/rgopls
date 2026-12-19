//! The seeds of the recorder in which an editor asks for inlay hints,
//! with the answers of gopls.

use super::refused::{Refused, compared};

/// Every seed in which an editor asks for the hints of the types of
/// declared variables, and of the values of constants, each kind on
/// alone, of a whole file, of its lines and of odd ranges.
#[test]
fn the_seeds_with_variable_and_constant_hints_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hinted.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// The same with the hints of parameter names and of the types of the
/// variables of a range.
#[test]
fn the_seeds_with_parameter_and_range_hints_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hinteda.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// The same with the hints of the types and the fields of composite
/// literals.
#[test]
fn the_seeds_with_literal_hints_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hintedb.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// The same with the hints of inferred type arguments and of dropped
/// errors.
#[test]
fn the_seeds_with_type_argument_and_error_hints_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hintedc.tsv");
    assert_eq!(compared(recorded), (Ok(2), Refused::new()));
}

/// Every seed in which an editor asks for hints in other files and
/// kinds of file, with every kind off or misspelt, after changes, and
/// in `go.mod` files that ask for other versions than the build selects.
#[test]
fn more_seeds_with_inlay_hints_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hintedx.tsv");
    assert_eq!(compared(recorded), (Ok(18), Refused::new()));
}
