//! Tests of the package a request asks for: what is kept of a check,
//! and when a package is checked once more.

use std::sync::Arc;

use super::{BAD_TEXT, SUB, Typed, found, package, pair, request};
use crate::metadata::{Graph, Id};

/// A diagnosis keeps what the checker found in the files of a package
/// with an open file, and a request about the package gets that. Of a
/// package on disk it keeps nothing: the request has that package
/// checked once more, not the ones it imports, and what is kept then
/// stands for the next request and the next diagnosis.
#[test]
fn a_request_gets_what_the_checker_found_in_its_package() {
    let asked = Id::from("m/use");
    let both = ["m/sub", "m/use"];
    for (closed, once_more) in [(false, 0), (true, 1)] {
        let (graph, mut world) = pair();
        world.closed = closed;
        let mut typed = Typed::default();
        found(&mut typed, &graph, &world, &both);
        assert_eq!(typed.checks, 2);
        let first = typed.inspect(request(&graph), &world, &asked).unwrap();
        assert_eq!(first.files.len(), 1);
        assert_eq!(first.errors.len(), 2);
        assert_eq!(typed.checks, 2 + once_more, "{closed}");
        let again = typed.inspect(request(&graph), &world, &asked).unwrap();
        assert!(Arc::ptr_eq(&first, &again), "{closed}");
        found(&mut typed, &graph, &world, &both);
        assert_eq!(typed.checks, 2 + once_more, "{closed}");
    }
}

/// A request about a package gets nothing where the package is not
/// checked: one the graph does not have, one that names a generic function,
/// one that imports such a package, and one Go's checker panics on.
/// The next request is answered all the same.
#[test]
fn a_request_about_a_package_that_is_not_checked_gets_nothing() {
    const GENERIC: &str = "file:///m/generic/g.go";
    const BAD: &str = "file:///m/bad/b.go";
    const OVER: &str = "file:///m/over/o.go";
    let packages = vec![
        package("m/sub", SUB, &[]),
        package("m/generic", GENERIC, &[]),
        package("m/bad", BAD, &[]),
        package("m/over", OVER, &["m/generic"]),
    ];
    let graph = Graph::default().with(packages);
    let (_, mut world) = pair();
    world.write(
        GENERIC,
        "package generic\n\nfunc G[T any](t T) T { return t }\n\nvar _ = G[int]\n",
    );
    world.write(BAD, BAD_TEXT);
    world.write(OVER, "package over\n\nimport _ \"m/generic\"\n");
    let mut typed = Typed::default();
    let mut inspect = |id: &str| typed.inspect(request(&graph), &world, &Id::from(id));
    for id in ["m/none", "m/generic", "m/over", "m/bad"] {
        assert!(inspect(id).is_none(), "{id}");
    }
    assert!(inspect("m/sub").is_some());
}
