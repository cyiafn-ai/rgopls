//! The seeds of the recorder in which an editor asks for references
//! to methods, with the answers of gopls. The package of the files
//! has an assembly file, so rgopls refuses by name the references to
//! the objects of its package scope, which assembly may name.

use super::refused::{Refused, compared};

/// The refusals of `count` objects of the package scope.
fn assembled(count: usize) -> Refused {
    let words = "references in packages with assembly files are not built yet";
    Refused::from([(words.to_owned(), count)])
}

/// Every seed in which an editor asks for the references, with the
/// declarations, at every token of a file of interfaces and the
/// types and methods behind them (value and pointer methods, an
/// embedded interface, promoted methods, `error`, generic types), and
/// with the package's test variant: the methods that correspond to a
/// method through interfaces in its package.
#[test]
fn the_seeds_with_references_to_methods_get_the_answers_of_gopls() {
    let recorded = include_bytes!("referencedm.tsv");
    assert_eq!(compared(recorded), (Ok(6), assembled(81)));
}

/// Every seed in which an editor asks for the references at every
/// token of a file of types and of a library of interfaces whose
/// methods differ from theirs in one part each: the methods that
/// correspond through the other package, found by fingerprints.
#[test]
fn the_seeds_with_references_to_methods_across_packages_get_the_answers_of_gopls() {
    let types = include_bytes!("referencedma.tsv");
    assert_eq!(compared(types), (Ok(9), assembled(154)));
    let library = include_bytes!("referencedml.tsv");
    assert_eq!(compared(library), (Ok(5), assembled(68)));
}
