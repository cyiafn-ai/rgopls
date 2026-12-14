//! The seeds of the recorder in which an editor asks for type
//! definitions, with the answers of gopls.

use super::sessions::answer;

/// Every seed in which an editor asks for type definitions: at every
/// token of the files of the folder `defs` and of a file with each
/// kind of type (defined and generic, pointers, slices, arrays,
/// channels, maps, structs, functions with no, one or two results,
/// basic types, untyped constants, `nil`, labels, package names,
/// built-ins and the name of a type switch), with ranges over several
/// nodes, over blanks and outside the file, of files of other kinds
/// and without a package, and with stand-ins for Go's `builtin.go`
/// and `unsafe.go` that leave basic types out.
#[cfg(unix)]
#[test]
fn the_seeds_with_type_definitions_get_the_answers_of_gopls() {
    let recorded = include_bytes!("typedefed.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(12));
}
